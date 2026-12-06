//! Plugin sources of the music-list plugins: public GitHub or Gitea repositories holding
//! `*.list.js` scripts at their root. A source is listed over the host's contents API, each
//! script's header says what it is, and installing one is the ordinary list-plugin install.
use crate::{list_plugins, storage::Storage};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io::Read, sync::Mutex, time::Duration};

const FILE: &str = "list-plugin-sources.json";
/// The sources every installation has; they cannot be removed. The first is the home of the
/// bundled plugins.
pub const BUILTIN: [&str; 2] = [
    "https://github.com/Mio888888/mio-music-plugins",
    "https://gitea.com/niamadoutraore89/mio-music-plugins",
];
const SOURCE_COUNT: usize = 16;
const PLUGINS_PER_SOURCE: usize = 24;
const LISTING_BYTES: u64 = 2 * 1024 * 1024;
static GATE: Mutex<()> = Mutex::new(());

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    /// Sources the user added, as normalised repository addresses.
    #[serde(default)]
    added: Vec<String>,
    /// Where each plugin installed from a source came from, by plugin name.
    #[serde(default)]
    origins: BTreeMap<String, String>,
}

/// The sources in display order and the recorded origins.
#[derive(Clone, Default)]
pub struct Sources {
    pub urls: Vec<String>,
    pub origins: BTreeMap<String, String>,
}

/// A plugin a source offers, with the script it was read from.
#[derive(Clone)]
pub struct Offered {
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    /// The logo written into the script as a PNG data URI; empty when there is none.
    pub icon: String,
    pub code: String,
}

/// How an offered plugin stands against what is installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    NotInstalled,
    Current,
    Update,
    /// The same name is installed from elsewhere. It is not updated from this source: an update
    /// keeps the plugin's configuration, server passwords included.
    Elsewhere,
}

pub fn is_builtin(url: &str) -> bool {
    BUILTIN.contains(&url)
}

/// `host/owner/repo`, for display.
pub fn label(url: &str) -> &str {
    url.strip_prefix("https://").unwrap_or(url)
}

struct Repository {
    host: String,
    owner: String,
    name: String,
}

impl Repository {
    /// An `https://host/owner/repo` address, with or without `.git` or a trailing slash.
    fn parse(raw: &str) -> Result<Self, String> {
        let invalid = || "请输入形如 https://github.com/用户/仓库 的地址".to_string();
        let url = mio_plugin::runtime_url(raw.trim()).map_err(|_| invalid())?;
        if url.scheme() != "https" || url.query().is_some() || url.fragment().is_some() {
            return Err(invalid());
        }
        let mut host = url.host_str().ok_or_else(invalid)?.to_ascii_lowercase();
        if let Some(port) = url.port() {
            host = format!("{host}:{port}");
        }
        let parts: Vec<&str> = url.path().split('/').filter(|p| !p.is_empty()).collect();
        let [owner, name] = parts[..] else {
            return Err(invalid());
        };
        let name = name.strip_suffix(".git").unwrap_or(name);
        if name.is_empty() {
            return Err(invalid());
        }
        Ok(Self {
            host,
            owner: owner.into(),
            name: name.into(),
        })
    }

    fn url(&self) -> String {
        format!("https://{}/{}/{}", self.host, self.owner, self.name)
    }

    /// GitHub's API lives on its own host; every other host is taken to be Gitea or Forgejo.
    fn contents_api(&self) -> String {
        let Self { host, owner, name } = self;
        if host == "github.com" {
            format!("https://api.github.com/repos/{owner}/{name}/contents")
        } else {
            format!("https://{host}/api/v1/repos/{owner}/{name}/contents")
        }
    }
}

fn read(store: &Storage) -> Result<Saved, String> {
    store
        .load::<Saved>(FILE)
        .map(Option::unwrap_or_default)
        .map_err(|_| "插件源列表损坏".into())
}

fn write(store: &Storage, saved: &Saved) -> Result<(), String> {
    store.save(FILE, saved).map_err(|_| "无法保存插件源".into())
}

fn view(saved: Saved) -> Sources {
    let mut urls: Vec<String> = BUILTIN.iter().map(|url| url.to_string()).collect();
    for url in saved.added {
        if !urls.contains(&url) {
            urls.push(url);
        }
    }
    Sources {
        urls,
        origins: saved.origins,
    }
}

pub fn sources(store: &Storage) -> Result<Sources, String> {
    let _gate = GATE.lock().map_err(|_| "插件源不可用")?;
    read(store).map(view)
}

/// Adds a repository; returns its normalised address.
pub fn add(store: &Storage, raw: &str) -> Result<String, String> {
    let url = Repository::parse(raw)?.url();
    let _gate = GATE.lock().map_err(|_| "插件源不可用")?;
    let mut saved = read(store)?;
    let known = BUILTIN
        .iter()
        .copied()
        .chain(saved.added.iter().map(String::as_str))
        .any(|old| old.eq_ignore_ascii_case(&url));
    if known {
        return Err("这个插件源已经添加过了".into());
    }
    if saved.added.len() + BUILTIN.len() >= SOURCE_COUNT {
        return Err(format!("最多添加 {SOURCE_COUNT} 个插件源"));
    }
    saved.added.push(url.clone());
    write(store, &saved)?;
    Ok(url)
}

/// Removes a source the user added. Plugins installed from it stay installed.
pub fn remove(store: &Storage, url: &str) -> Result<(), String> {
    if is_builtin(url) {
        return Err("内置插件源不能删除".into());
    }
    let _gate = GATE.lock().map_err(|_| "插件源不可用")?;
    let mut saved = read(store)?;
    saved.added.retain(|old| old != url);
    write(store, &saved)
}

fn listing(repository: &Repository) -> Result<Vec<u8>, String> {
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::limited(5))
        // GitHub refuses requests that name no client.
        .user_agent("mio-music")
        .build()
        .map_err(|_| "无法创建下载客户端")?;
    let response = client
        .get(repository.contents_api())
        .header("Accept", "application/json")
        .send()
        .map_err(|_| "连接插件源失败或超时")?;
    let status = response.status().as_u16();
    if !response.status().is_success() {
        return Err(match status {
            404 => "没有找到这个仓库（需要是公开仓库）".into(),
            403 | 429 => "插件源请求过于频繁，请稍后再试".into(),
            _ => format!("插件源返回 HTTP {status}"),
        });
    }
    let mut body = Vec::new();
    response
        .take(LISTING_BYTES + 1)
        .read_to_end(&mut body)
        .map_err(|_| "读取插件源失败")?;
    if body.len() as u64 > LISTING_BYTES {
        return Err("插件源目录过大".into());
    }
    Ok(body)
}

/// The first `icon: 'data:image/png;base64,…'` literal of a script, read without running it.
fn declared_logo(code: &str) -> String {
    const PREFIX: &str = "data:image/png;base64,";
    for (start, _) in code.match_indices(PREFIX) {
        let before = &code[..start];
        let Some(quote) = before
            .chars()
            .last()
            .filter(|c| matches!(c, '\'' | '"' | '`'))
        else {
            continue;
        };
        let key = before[..before.len() - 1].trim_end().strip_suffix(':');
        if !key.is_some_and(|key| key.trim_end().ends_with("icon")) {
            continue;
        }
        if let Some(end) = code[start..].find(quote).filter(|end| *end <= 65536) {
            return code[start..start + end].to_owned();
        }
    }
    String::new()
}

fn offered(code: String) -> Option<Offered> {
    use crate::plugin_catalog::header;
    let name = header(&code, "name");
    if name.is_empty() || !list_plugins::is_list_plugin(&code) {
        return None;
    }
    Some(Offered {
        version: header(&code, "version"),
        author: header(&code, "author"),
        description: header(&code, "description"),
        icon: declared_logo(&code),
        name,
        code,
    })
}

/// The plugins a source offers. The scripts are downloaded but not run.
pub fn fetch(url: &str) -> Result<Vec<Offered>, String> {
    #[derive(Deserialize)]
    struct Entry {
        name: String,
        #[serde(rename = "type")]
        kind: String,
        download_url: Option<String>,
    }
    let repository = Repository::parse(url)?;
    let entries: Vec<Entry> =
        serde_json::from_slice(&listing(&repository)?).map_err(|_| "插件源返回的目录无法识别")?;
    let scripts: Vec<String> = entries
        .into_iter()
        .filter(|e| e.kind == "file" && e.name.ends_with(".list.js"))
        .filter_map(|e| e.download_url)
        .filter(|link| link.starts_with("https://"))
        .take(PLUGINS_PER_SOURCE)
        .collect();
    if scripts.is_empty() {
        return Err("这个仓库根目录下没有 *.list.js 插件".into());
    }
    let results: Vec<Result<String, String>> = std::thread::scope(|scope| {
        scripts
            .iter()
            .map(|link| scope.spawn(move || crate::online::Online::download_plugin(link)))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|task| task.join().unwrap_or_else(|_| Err("插件下载失败".into())))
            .collect()
    });
    let mut failure = None;
    let mut plugins = Vec::new();
    for result in results {
        match result {
            Ok(code) => plugins.extend(offered(code)),
            Err(error) => failure = Some(error),
        }
    }
    match failure {
        Some(error) if plugins.is_empty() => Err(error),
        _ => Ok(plugins),
    }
}

/// `installed` is the version of the plugin of the same name, `origin` where that one was
/// recorded to come from, and `bundled` whether it ships with the application.
pub fn standing(
    source: &str,
    offered: &str,
    installed: Option<&str>,
    origin: Option<&str>,
    bundled: bool,
) -> Standing {
    use crate::plugin_catalog::version_key;
    let Some(installed) = installed else {
        return Standing::NotInstalled;
    };
    // A bundled plugin only follows its own home; one of unknown origin (installed from a
    // file or an address) may be updated from any source that carries its name.
    let expected = origin.or(bundled.then_some(BUILTIN[0]));
    if expected.is_some_and(|expected| expected != source) {
        Standing::Elsewhere
    } else if version_key(offered) > version_key(installed) {
        Standing::Update
    } else {
        Standing::Current
    }
}

/// Installs or updates a plugin from a source and records where it came from. An update keeps
/// the configuration and leaves a switched-off plugin off.
pub fn install(
    store: &Storage,
    source: &str,
    plugin: &Offered,
) -> Result<list_plugins::StoredListPlugin, String> {
    let disabled = list_plugins::installed(store)?
        .iter()
        .any(|p| p.name == plugin.name && !p.enabled);
    let stored = list_plugins::install(store, plugin.code.clone())?;
    if disabled {
        list_plugins::set_enabled(store, &stored.id, false)?;
    }
    let _gate = GATE.lock().map_err(|_| "插件源不可用")?;
    let mut saved = read(store)?;
    saved.origins.insert(stored.name.clone(), source.to_owned());
    write(store, &saved)?;
    Ok(stored)
}
