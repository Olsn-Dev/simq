//! Keeps the in-memory mirror and the GitHub repository equal, like the
//! desktop app's transport thread (`github::mirror_once`), but as an async
//! task on the page.
//!
//! The events are also kept in the browser's local storage, so that the next
//! visit shows the queue at once and only fetches what is new.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::Deserialize;

use crate::blobs;
use crate::fsx;
use crate::github::{
    op_path, read_limited, GithubConfig, Listing, RemoteError, RemoteState, RemoteStatus,
    BACKGROUND_POLL_INTERVAL, POLL_INTERVAL,
};
use crate::ops::{self, FORMAT_FILE, FORMAT_VERSION, MAX_FILE_BYTES, OPS_DIR};
use crate::web::github::WebGithub;
use crate::web::storage;

/// Events asked for in one GraphQL request.
const BATCH: usize = 80;
const UPLOAD_ATTEMPTS: usize = 4;

/// Handle to the transport task. The task stops when the handle is dropped.
pub struct Transport {
    wake: Rc<Cell<bool>>,
    stop: Rc<Cell<bool>>,
}

impl Transport {
    /// Run a round now instead of waiting for the next interval.
    pub fn wake(&self) {
        self.wake.set(true);
    }
}

impl Drop for Transport {
    fn drop(&mut self) {
        self.stop.set(true);
    }
}

#[derive(Default)]
struct MirrorState {
    etag: Option<String>,
    known: HashSet<String>,
    listed: bool,
    format_sha: Option<String>,
    remote_newer: bool,
}

#[derive(Default)]
struct Round {
    downloaded: usize,
    pending: usize,
    pending_files: usize,
    error: Option<RemoteError>,
}

#[derive(Deserialize)]
struct FormatProbe {
    format_version: u32,
}

/// Events that are in the repository are kept under one prefix, the
/// page's own events that have not been sent yet under another. Then a visit
/// without network knows which changes are still waiting to be sent.
fn storage_prefix(repo: &str, in_repo: bool) -> String {
    if in_repo {
        format!("simq-op:{repo}:")
    } else {
        format!("simq-new:{repo}:")
    }
}

/// Puts the events kept from earlier visits back into the in-memory folder.
/// Returns what is kept, and whether each one is known to be in the repository.
fn restore(repo: &str, folder: &Path) -> HashMap<String, bool> {
    let mut kept = HashMap::new();
    for in_repo in [true, false] {
        let prefix = storage_prefix(repo, in_repo);
        for key in storage::keys(&prefix) {
            let rel = &key[prefix.len()..];
            let valid = rel == FORMAT_FILE || op_path(rel).is_some();
            let Some(text) = storage::get(&key).filter(|_| valid) else {
                storage::remove(&key);
                continue;
            };
            let path = folder.join(rel);
            if let Some(parent) = path.parent() {
                let _ = fsx::create_dir_all(parent);
            }
            if !fsx::exists(&path) {
                let _ = fsx::write(&path, text.as_bytes());
            }
            kept.insert(rel.to_string(), in_repo);
        }
    }
    kept
}

/// Keeps the events in the folder that are not kept yet, and moves those that
/// have reached the repository since.
fn persist(
    repo: &str,
    folder: &Path,
    known: &HashSet<String>,
    kept: &RefCell<HashMap<String, bool>>,
) {
    let mut kept = kept.borrow_mut();
    for (rel, bytes) in fsx::files_under(folder) {
        if !(rel == FORMAT_FILE || op_path(&rel).is_some()) {
            continue;
        }
        let in_repo = known.contains(&rel);
        if kept.get(&rel) == Some(&in_repo) {
            continue;
        }
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        // A full storage only means the next visit fetches more.
        if storage::set(&format!("{}{rel}", storage_prefix(repo, in_repo)), &text) {
            storage::remove(&format!("{}{rel}", storage_prefix(repo, !in_repo)));
            kept.insert(rel, in_repo);
        }
    }
}

/// Writes a downloaded event into the folder, if it is a valid new one.
fn store_event(folder: &Path, path: &str, bytes: &[u8]) -> bool {
    let Some((dir, name)) = op_path(path) else {
        return false;
    };
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return false;
    }
    let target_dir = folder.join(OPS_DIR).join(dir);
    let target = target_dir.join(name);
    !fsx::exists(&target)
        && fsx::create_dir_all(&target_dir).is_ok()
        && ops::write_new_file(&target, bytes).is_ok()
}

async fn upload_with_retry(
    remote: &WebGithub,
    path: &str,
    bytes: &[u8],
) -> Result<(), RemoteError> {
    let mut last = RemoteError::Conflict;
    for _ in 0..UPLOAD_ATTEMPTS {
        match remote.upload(path, bytes).await {
            Ok(()) | Err(RemoteError::Exists) => return Ok(()),
            Err(RemoteError::Conflict) => last = RemoteError::Conflict,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

/// One round: fetch what is new in the repository, send what is new locally.
async fn mirror_once(remote: &WebGithub, folder: &Path, state: &mut MirrorState) -> Round {
    let mut round = Round::default();
    let ops_dir = folder.join(OPS_DIR);
    let _ = fsx::create_dir_all(&ops_dir);

    match remote.list(state.etag.as_deref()).await {
        Ok(Listing::Unchanged) => {}
        Ok(Listing::Files { etag, files }) => {
            state.known = files.iter().map(|f| f.path.clone()).collect();
            state.listed = true;
            let mut complete = true;
            if let Some(format) = files.iter().find(|f| f.path == FORMAT_FILE) {
                if state.format_sha.as_deref() != Some(format.sha.as_str()) {
                    match remote.download(FORMAT_FILE).await {
                        Ok(bytes) => {
                            state.format_sha = Some(format.sha.clone());
                            let version = serde_json::from_slice::<FormatProbe>(&bytes)
                                .map(|probe| probe.format_version)
                                .unwrap_or(0);
                            state.remote_newer = version > FORMAT_VERSION;
                            if state.remote_newer {
                                let _ = fsx::write(folder.join(FORMAT_FILE), &bytes);
                            }
                        }
                        Err(e) => {
                            round.error = Some(e);
                            complete = false;
                        }
                    }
                }
            }
            // The events this page does not have yet.
            let missing: Vec<String> = files
                .iter()
                .filter(|f| f.size <= MAX_FILE_BYTES)
                .filter_map(|f| {
                    let (dir, name) = op_path(&f.path)?;
                    (!fsx::exists(ops_dir.join(dir).join(name))).then(|| f.path.clone())
                })
                .collect();
            for batch in missing.chunks(BATCH) {
                if round.error.is_some() {
                    complete = false;
                    break;
                }
                // Many at once through GraphQL; what it does not give, one by one.
                let fetched = remote.download_many(batch).await.unwrap_or_default();
                let mut got = HashSet::new();
                for (path, bytes) in fetched {
                    if store_event(folder, &path, &bytes) {
                        round.downloaded += 1;
                    }
                    got.insert(path);
                }
                for path in batch.iter().filter(|p| !got.contains(*p)) {
                    match remote.download(path).await {
                        Ok(bytes) => {
                            if store_event(folder, path, &bytes) {
                                round.downloaded += 1;
                            }
                        }
                        Err(e) => {
                            round.error = Some(e);
                            complete = false;
                            break;
                        }
                    }
                }
            }
            // If we were interrupted, ask for the whole list again next time.
            state.etag = if complete { etag } else { None };
        }
        Err(e) => round.error = Some(e),
    }

    let local = ops::scan_ops(folder)
        .map(|scan| scan.entries)
        .unwrap_or_default();
    // The web app uploads no files of its own (GitHub blocks that for web
    // pages), so there is nothing to send before the events.
    round.pending_files = blobs::local_files(folder).len();
    if round.error.is_none() && state.listed && !state.remote_newer {
        if !state.known.contains(FORMAT_FILE) {
            if let Some(bytes) = read_limited(&folder.join(FORMAT_FILE)) {
                match upload_with_retry(remote, FORMAT_FILE, &bytes).await {
                    Ok(()) => {
                        state.known.insert(FORMAT_FILE.to_string());
                    }
                    Err(e) => round.error = Some(e),
                }
            }
        }
        for entry in &local {
            if round.error.is_some() {
                break;
            }
            let path = format!("{OPS_DIR}/{}", entry.rel);
            if state.known.contains(&path) {
                continue;
            }
            let Some(bytes) = read_limited(&entry.path) else {
                continue;
            };
            match upload_with_retry(remote, &path, &bytes).await {
                Ok(()) => {
                    state.known.insert(path);
                }
                Err(e) => round.error = Some(e),
            }
        }
    }
    round.pending = local
        .iter()
        .filter(|entry| !state.known.contains(&format!("{OPS_DIR}/{}", entry.rel)))
        .count();
    round
}

/// Starts the task that mirrors `folder` against the repository. `report` is
/// called after every round with the status and whether events were downloaded.
pub fn spawn(
    config: GithubConfig,
    folder: PathBuf,
    background: Arc<AtomicBool>,
    report: Box<dyn Fn(RemoteStatus, bool)>,
) -> std::io::Result<Transport> {
    let kept = Rc::new(RefCell::new(restore(&config.repo, &folder)));
    let wake = Rc::new(Cell::new(false));
    let stop = Rc::new(Cell::new(false));
    let (task_wake, task_stop) = (Rc::clone(&wake), Rc::clone(&stop));
    wasm_bindgen_futures::spawn_local(async move {
        let remote = WebGithub::new(&config);
        // What is known to be in the repository already, until the first listing.
        let mut state = MirrorState {
            known: kept
                .borrow()
                .iter()
                .filter(|(_, in_repo)| **in_repo)
                .map(|(rel, _)| rel.clone())
                .collect(),
            ..MirrorState::default()
        };
        let mut last_ok_ms = None;
        while !task_stop.get() {
            task_wake.set(false);
            let round = mirror_once(&remote, &folder, &mut state).await;
            if task_stop.get() {
                break;
            }
            persist(&config.repo, &folder, &state.known, &kept);
            let state_now = match &round.error {
                None => {
                    last_ok_ms = Some(crate::sync::now_ms());
                    RemoteState::Ok
                }
                Some(RemoteError::Offline(_)) => RemoteState::Offline,
                Some(e) => RemoteState::Error(e.text()),
            };
            report(
                RemoteStatus {
                    repo: config.repo.clone(),
                    state: state_now,
                    pending: round.pending,
                    pending_files: round.pending_files,
                    last_ok_ms,
                    token_expires_ms: remote.token_expires_ms.get(),
                },
                round.downloaded > 0,
            );
            // Wait for the interval, or less if someone wakes us.
            let interval = if background.load(Ordering::Relaxed) {
                BACKGROUND_POLL_INTERVAL
            } else {
                POLL_INTERVAL
            };
            let mut waited = 0;
            while waited < interval.as_millis() as i32 && !task_wake.get() && !task_stop.get() {
                crate::web::sleep(250).await;
                waited += 250;
            }
        }
    });
    Ok(Transport { wake, stop })
}
