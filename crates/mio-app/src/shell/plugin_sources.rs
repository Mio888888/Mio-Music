//! The plugin sources view of the list-plugin section: managing the repositories
//! (`mio_core::list_plugin_sources`) and installing or updating what they offer.
use super::plugin_manager::{
    card_footer, card_grid, card_head, plugin_card, state_block, status_pill,
};
use super::*;
use crate::list_plugin_sources::{self as repo, Offered, Standing};
use crate::skin::glass;
use gpui_kit::component::{
    Sizable, WindowExt,
    button::ButtonVariants,
    input::{Input, InputEvent, InputState},
    notification::Notification,
};
use std::{collections::BTreeMap, sync::Arc};

/// What a source answered.
#[derive(Clone)]
enum Catalog {
    Loading,
    Ready(Arc<Vec<Offered>>),
    Failed(String),
}

pub(super) struct PluginSourcesUi {
    /// The list-plugin section shows the sources instead of the installed plugins.
    pub(super) show: bool,
    sources: repo::Sources,
    catalog: BTreeMap<String, Catalog>,
    input: Entity<InputState>,
}

impl PluginSourcesUi {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Mio>) -> (Self, Subscription) {
        let input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("https://github.com/owner/repository")
        });
        let subscription = cx.subscribe_in(&input, window, |this, _, event, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.add_plugin_source(window, cx);
            }
        });
        (
            Self {
                show: false,
                sources: Default::default(),
                catalog: BTreeMap::new(),
                input,
            },
            subscription,
        )
    }
}

impl Mio {
    /// Switches the section; the first look at the sources reads them.
    pub(super) fn show_plugin_sources(&mut self, show: bool, cx: &mut Context<Self>) {
        self.plugin_sources.show = show;
        if show {
            self.reload_source_list(cx);
            for url in self.plugin_sources.sources.urls.clone() {
                // What failed is tried again; what was read stays until it is refreshed.
                if matches!(
                    self.plugin_sources.catalog.get(&url),
                    None | Some(Catalog::Failed(_))
                ) {
                    self.load_plugin_source(url, cx);
                }
            }
        }
        cx.notify();
    }

    fn reload_source_list(&mut self, cx: &mut Context<Self>) {
        if let Some(store) = &self.store {
            match repo::sources(store) {
                Ok(sources) => self.plugin_sources.sources = sources,
                Err(error) => self.online_error = Some(error),
            }
        }
        cx.notify();
    }

    fn load_plugin_source(&mut self, url: String, cx: &mut Context<Self>) {
        if matches!(
            self.plugin_sources.catalog.get(&url),
            Some(Catalog::Loading)
        ) {
            return;
        }
        self.plugin_sources
            .catalog
            .insert(url.clone(), Catalog::Loading);
        let wanted = url.clone();
        let task = cx
            .background_executor()
            .spawn(async move { repo::fetch(&wanted) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                // Removed while it was being read.
                if !this.plugin_sources.sources.urls.contains(&url) {
                    return;
                }
                let state = match result {
                    Ok(plugins) => Catalog::Ready(Arc::new(plugins)),
                    Err(error) => Catalog::Failed(error),
                };
                this.plugin_sources.catalog.insert(url, state);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn add_plugin_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(store) = self.store.clone() else {
            return;
        };
        let raw = self
            .plugin_sources
            .input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if raw.is_empty() {
            return;
        }
        match repo::add(&store, &raw) {
            Ok(url) => {
                self.plugin_sources
                    .input
                    .update(cx, |field, cx| field.set_value("", window, cx));
                self.reload_source_list(cx);
                self.load_plugin_source(url, cx);
            }
            Err(error) => window.push_notification(Notification::error(error), cx),
        }
    }

    fn remove_plugin_source(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(store) = self.store.clone() else {
            return;
        };
        match repo::remove(&store, url) {
            Ok(()) => {
                self.plugin_sources.catalog.remove(url);
                self.reload_source_list(cx);
            }
            Err(error) => window.push_notification(Notification::error(error), cx),
        }
    }

    /// Installs or updates one plugin of a source.
    pub(super) fn install_from_source(
        &mut self,
        url: String,
        plugin: Offered,
        update: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.online_busy {
            return;
        }
        let Some(store) = self.store.clone() else {
            return;
        };
        self.online_busy = true;
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { repo::install(&store, &url, &plugin) });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.reload_source_list(cx);
                match result {
                    Ok(stored) if update => {
                        this.online_busy = false;
                        this.online_error = None;
                        let text = if this.english {
                            format!("Updated {} to v{}", stored.title(), stored.version)
                        } else {
                            format!("已将 {} 更新到 v{}", stored.title(), stored.version)
                        };
                        window.push_notification(Notification::success(text), cx);
                        this.list_providers_changed(cx);
                    }
                    result => this.finish_list_install(result, window, cx),
                }
            });
        })
        .detach();
    }

    /// Reads every source that has not been read yet, so the updates are known without anyone
    /// opening the sources tab.
    pub(super) fn check_plugin_updates(&mut self, cx: &mut Context<Self>) {
        self.reload_source_list(cx);
        for url in self.plugin_sources.sources.urls.clone() {
            if !self.plugin_sources.catalog.contains_key(&url) {
                self.load_plugin_source(url, cx);
            }
        }
    }

    /// The installed plugins that a source offers a newer version of: plugin name to the source
    /// and the version on offer.
    pub(super) fn plugin_updates(&self) -> BTreeMap<String, (String, String)> {
        let mut found = BTreeMap::new();
        for url in &self.plugin_sources.sources.urls {
            let Some(Catalog::Ready(plugins)) = self.plugin_sources.catalog.get(url) else {
                continue;
            };
            for plugin in plugins.iter() {
                if self.source_standing(url, plugin).0 == Standing::Update {
                    found
                        .entry(plugin.name.clone())
                        .or_insert_with(|| (url.clone(), plugin.version.clone()));
                }
            }
        }
        found
    }

    /// Updates an installed plugin from the source that offers a newer version of it.
    pub(super) fn update_plugin(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((url, _)) = self.plugin_updates().remove(name) else {
            return;
        };
        let Some(Catalog::Ready(plugins)) = self.plugin_sources.catalog.get(&url) else {
            return;
        };
        if let Some(plugin) = plugins.iter().find(|p| p.name == name).cloned() {
            self.install_from_source(url, plugin, true, window, cx);
        }
    }

    /// How a source's plugin stands, and the installed version if there is one.
    fn source_standing(&self, url: &str, plugin: &Offered) -> (Standing, Option<&str>) {
        let installed = self.list_plugins.iter().find(|p| p.name == plugin.name);
        let standing = repo::standing(
            url,
            &plugin.version,
            installed.map(|p| p.version.as_str()),
            self.plugin_sources
                .sources
                .origins
                .get(&plugin.name)
                .map(String::as_str),
            installed.is_some_and(|p| p.bundled()),
        );
        (standing, installed.map(|p| p.version.as_str()))
    }

    /// Address field, then every source with the plugins it offers.
    pub(super) fn plugin_source_view(&self, columns: usize, cx: &mut Context<Self>) -> Div {
        let mode = self.ui_colors();
        let primary = color(mode, "--td-text-color-primary");
        let secondary = color(mode, "--td-text-color-secondary");
        let en = self.english;
        let busy = self.online_busy;
        let tr = move |zh: &str, en_text: &str| if en { en_text } else { zh }.to_string();

        let add = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(14.))
            .rounded(px(20.))
            .border_1()
            .border_color(crate::skin::glass::sheet(0.18))
            .bg(glass::panel_fill(false))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.plugin_sources.input).small()),
                    )
                    .child(
                        Button::new("plugin-source-add")
                            .label(tr("添加插件源", "Add source"))
                            .primary()
                            .small()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.add_plugin_source(window, cx)
                            })),
                    ),
            )
            .child(div().text_size(px(12.)).text_color(secondary).child(tr(
                "支持公开的 GitHub / Gitea 仓库（根目录放置 *.list.js）。插件脚本可以访问网络，请只添加可信的来源。",
                "Public GitHub or Gitea repositories with *.list.js at their root. Plugin scripts can use the network, so only add sources you trust.",
            )));

        let mut view = div().flex().flex_col().gap(px(14.)).child(add);
        for (index, url) in self.plugin_sources.sources.urls.iter().enumerate() {
            let state = self
                .plugin_sources
                .catalog
                .get(url)
                .cloned()
                .unwrap_or(Catalog::Loading);
            let refresh_url = url.clone();
            let remove_url = url.clone();
            let label = repo::label(url);
            let (host, path) = label.split_once('/').unwrap_or(("", label));
            let heading = div()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(4.))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(path.to_string()),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(12.))
                        .text_color(secondary)
                        .child(host.to_string()),
                )
                .when(repo::is_builtin(url), |row| {
                    row.child(
                        plugin_manager::chip(tr("内置", "Built-in"), secondary).flex_shrink_0(),
                    )
                })
                .child(div().flex_1())
                .child(
                    Button::new(("plugin-source-refresh", index))
                        .label(self.t("common.refresh"))
                        .ghost()
                        .small()
                        .disabled(matches!(state, Catalog::Loading))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.load_plugin_source(refresh_url.clone(), cx)
                        })),
                )
                .when(!repo::is_builtin(url), |row| {
                    row.child(
                        Button::new(("plugin-source-remove", index))
                            .label(tr("删除", "Remove"))
                            .ghost()
                            .danger()
                            .small()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.remove_plugin_source(&remove_url, window, cx)
                            })),
                    )
                });
            let body = match state {
                Catalog::Loading => state_block(
                    "plugin-source-loading",
                    tr("正在读取插件源…", "Reading the source…"),
                    None,
                    secondary,
                    secondary,
                )
                .into_any_element(),
                Catalog::Failed(error) => state_block(
                    "plugin-source-failed",
                    tr("无法读取插件源", "The source could not be read"),
                    Some(error),
                    color(mode, "--td-error-color"),
                    secondary,
                )
                .into_any_element(),
                Catalog::Ready(plugins) => {
                    let cards = plugins
                        .iter()
                        .enumerate()
                        .map(|(position, plugin)| {
                            let (standing, installed) = self.source_standing(url, plugin);
                            let status = div().when_some(
                                match standing {
                                    Standing::NotInstalled => None,
                                    Standing::Current => Some((
                                        tr("已安装", "Installed"),
                                        Some(rgb(glass::GREEN).into()),
                                    )),
                                    Standing::Update => Some((
                                        tr("可更新", "Update available"),
                                        Some(rgb(0xffd28c).into()),
                                    )),
                                    Standing::Elsewhere => {
                                        Some((tr("同名已安装", "Name in use"), None))
                                    }
                                },
                                |slot, (text, dot)| slot.child(status_pill(text, dot)),
                            );
                            let meta = match (&standing, installed) {
                                (Standing::Update, Some(old)) => {
                                    format!("v{old} → v{} · {}", plugin.version, plugin.author)
                                }
                                _ => format!("v{} · {}", plugin.version, plugin.author),
                            };
                            let action =
                                |label: String, update: bool| {
                                    let url = url.clone();
                                    let plugin = plugin.clone();
                                    Button::new(SharedString::from(format!(
                                        "plugin-source-install-{index}-{position}"
                                    )))
                                    .label(label)
                                    .primary()
                                    .small()
                                    .disabled(busy)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.install_from_source(
                                            url.clone(),
                                            plugin.clone(),
                                            update,
                                            window,
                                            cx,
                                        )
                                    }))
                                };
                            let foot = card_footer().mt_auto().map(|row| match standing {
                                Standing::NotInstalled => {
                                    row.child(action(tr("安装", "Install"), false))
                                }
                                Standing::Update => row.child(action(tr("更新", "Update"), true)),
                                Standing::Current => row.child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(secondary)
                                        .child(tr("已是最新版本", "Up to date")),
                                ),
                                Standing::Elsewhere => row.child(
                                    div().text_size(px(12.)).text_color(secondary).child(tr(
                                        "同名插件来自其他来源，卸载后可从这里安装",
                                        "Installed from elsewhere; uninstall it to use this one",
                                    )),
                                ),
                            });
                            plugin_card(
                                SharedString::from(format!("offered-{index}-{position}")),
                                standing == Standing::Update,
                            )
                            .child(card_head(
                                &plugin.icon,
                                plugin.name.clone(),
                                Some(meta),
                                None,
                                status,
                                secondary,
                            ))
                            .when(!plugin.description.is_empty(), |card| {
                                card.child(
                                    div()
                                        .text_size(px(13.))
                                        .line_height(px(20.))
                                        .text_color(secondary)
                                        .child(plugin.description.clone()),
                                )
                            })
                            .child(foot)
                        })
                        .collect();
                    card_grid(cards, columns).into_any_element()
                }
            };
            view = view.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .text_color(primary)
                    .child(heading)
                    .child(body),
            );
        }
        view
    }
}
