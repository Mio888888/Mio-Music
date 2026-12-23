//! Automatic mode: when the playback plugin in use cannot give a song, or gives only a clip of
//! it, the other installed playback plugins are asked in turn.
use super::{InstalledPlugin, PluginRegistry};
use mio_plugin::{LogLine, Plugin};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, RwLock},
    time::{Duration, Instant},
};

#[derive(Clone)]
pub(super) struct Candidate {
    pub id: String,
    code: String,
    pub plugin: Arc<Plugin>,
}

/// The installed plugins in list order; `None` while the mode is off.
static CANDIDATES: RwLock<Option<Arc<[Candidate]>>> = RwLock::new(None);

/// No further plugin is asked once a song has taken this long.
pub(super) const BUDGET: Duration = Duration::from_secs(60);
/// A plugin that took this long to fail is asked last for a while, so that a dead server does
/// not delay every song.
const SLOW: Duration = Duration::from_secs(5);
const SLOW_FOR: Duration = Duration::from_secs(5 * 60);
/// When a plugin (by id) last failed slowly for a source.
static FAILED_SLOWLY: Mutex<Option<HashMap<(String, String), Instant>>> = Mutex::new(None);

pub fn enabled() -> bool {
    CANDIDATES.read().is_ok_and(|current| current.is_some())
}

pub(super) fn candidates() -> Option<Arc<[Candidate]>> {
    CANDIDATES.read().ok()?.clone()
}

/// Follows the registry just read or saved. Unchanged plugins keep their live logs.
pub(super) fn sync(registry: &PluginRegistry) {
    let Ok(mut current) = CANDIDATES.write() else {
        return;
    };
    if !registry.auto {
        *current = None;
        return;
    }
    let old = current.take().unwrap_or_default();
    *current = Some(
        registry
            .plugins
            .iter()
            .map(|installed| {
                old.iter()
                    .find(|c| c.id == installed.id && c.code == installed.code)
                    .cloned()
                    .unwrap_or_else(|| candidate(installed))
            })
            .collect(),
    );
}

fn candidate(installed: &InstalledPlugin) -> Candidate {
    Candidate {
        id: installed.id.clone(),
        code: installed.code.clone(),
        // Validated when it was installed, so the script need not run again to describe itself.
        plugin: Arc::new(Plugin::installed(
            installed.code.clone(),
            installed.name.clone(),
            installed.version.clone(),
            installed.author.clone(),
            installed.description.clone(),
            installed.sources.clone(),
        )),
    }
}

/// What a plugin has logged while standing in for the one in use.
pub fn logs(id: &str) -> Vec<LogLine> {
    candidates()
        .and_then(|all| all.iter().find(|c| c.id == id).map(|c| c.plugin.logs()))
        .unwrap_or_default()
}

pub(super) fn slow(id: &str, source: &str) -> bool {
    FAILED_SLOWLY.lock().is_ok_and(|failed| {
        failed
            .as_ref()
            .and_then(|failed| failed.get(&(id.to_owned(), source.to_owned())))
            .is_some_and(|at| at.elapsed() < SLOW_FOR)
    })
}

pub(super) fn record(id: &str, source: &str, ok: bool, took: Duration) {
    let Ok(mut failed) = FAILED_SLOWLY.lock() else {
        return;
    };
    let failed = failed.get_or_insert_default();
    let key = (id.to_owned(), source.to_owned());
    if ok {
        failed.remove(&key);
    } else if took >= SLOW {
        failed.insert(key, Instant::now());
    }
}
