//! Newer versions of the playback plugins: found from the notice the plugin in use raises
//! itself (`lx.send('updateAlert', …)`) and from the address each plugin was downloaded from,
//! and applied in place with one click.
use super::*;
use gpui_kit::component::{WindowExt, notification::Notification};

impl Mio {
    /// Whether any plugin, playback or music list, has a newer version on offer.
    pub(super) fn has_plugin_updates(&self) -> bool {
        !self.playback_updates.is_empty() || !self.plugin_updates().is_empty()
    }

    /// Takes the update the plugin in use announced when it started. A plugin that no longer
    /// announces one stays listed until it is updated or the list is checked again.
    pub(super) fn note_announced_update(&mut self) {
        let Some(online) = self.online.as_ref().filter(|online| !online.id.is_empty()) else {
            return;
        };
        if let Some(update) = online.announced_update() {
            self.playback_updates.insert(online.id.clone(), update);
        }
    }

    /// Looks at the address every installed plugin came from, in the background.
    pub(super) fn check_playback_updates(&mut self, cx: &mut Context<Self>) {
        self.note_announced_update();
        let Some(store) = self.store.clone() else {
            return;
        };
        let task = cx
            .background_executor()
            .spawn(async move { crate::online::Online::origin_updates(&store) });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(found) = found {
                    for (id, update) in found {
                        this.playback_updates.entry(id).or_insert(update);
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Replaces an installed playback plugin with the newer version on offer.
    pub(super) fn update_playback_plugin(
        &mut self,
        id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.online_busy {
            return;
        }
        let Some(update) = self.playback_updates.get(&id).cloned() else {
            return;
        };
        let Some(store) = self.store.clone() else {
            return;
        };
        self.online_busy = true;
        self.online_error = None;
        let existing = self.online.clone();
        let target = id.clone();
        let task = cx.background_executor().spawn(async move {
            crate::online::Online::update_playback(store, &target, &update.url, existing)
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.online_busy = false;
                match result {
                    Ok(client) => {
                        this.playback_updates.remove(&id);
                        this.refresh_installed_plugins();
                        let plugin = this.installed_plugins.iter().find(|p| p.id == id);
                        let name = plugin.map(|p| p.name.clone()).unwrap_or_default();
                        let version = plugin.map(|p| p.version.clone()).unwrap_or_default();
                        let text = match (this.english, version.is_empty()) {
                            (true, true) => format!("Updated {name}"),
                            (true, false) => format!("Updated {name} to v{version}"),
                            (false, true) => format!("已更新 {name}"),
                            (false, false) => format!("已将 {name} 更新到 v{version}"),
                        };
                        if let Some(client) = client {
                            this.online = Some(client);
                            this.note_announced_update();
                            this.active_plugin_changed(cx);
                        }
                        window.push_notification(Notification::success(text), cx);
                    }
                    Err(error) => window.push_notification(Notification::error(error), cx),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
