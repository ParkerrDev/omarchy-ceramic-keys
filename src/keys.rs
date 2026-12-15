//! The keyboards: every one that is plugged in is listened to, and each key
//! press is passed on as the kind of key it was and nothing more.
//!
//! This reads the keyboards themselves (`/dev/input/event*`), which is what a
//! program has to do on Wayland to hear a key that was not typed into its own
//! window. That is everything that is typed, so what this file does with it is
//! kept as small as it can be: a key code goes into [`ceramickeys::classify`]
//! on the line it arrives on, and only one of three kinds comes out. No code is
//! stored, compared with another, written anywhere or sent anywhere.

use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender, SyncSender, TrySendError};
use std::thread;
use std::time::Duration;

use ceramickeys::{Pool, classify, never_mind};
use evdev::{Device, EventSummary, KeyCode};

/// More keyboards than this are not listened to.
const MAX_KEYBOARDS: usize = 16;
/// More device nodes than this are not looked at.
const MAX_NODES: usize = 256;
/// More events than this from one reading are left for the next.
const MAX_BATCH: usize = 256;
/// How often to look for a keyboard that was plugged in.
const LOOK_EVERY: Duration = Duration::from_secs(3);
const PRESSED: i32 = 1;

/// When a device node was made: a keyboard unplugged and another plugged in
/// can get the same name, and this tells them apart.
type Made = (i64, i64);

/// A keyboard somebody types on: it has letters, a space bar and Enter, and it
/// is a device of the machine's. A keyboard a program makes (a remote
/// desktop's, a shared keyboard's) has no physical path and is left out: its
/// keys were pressed somewhere else.
fn is_keyboard(device: &Device) -> bool {
    let Some(keys) = device.supported_keys() else { return false };
    let typed_on = [KeyCode::KEY_A, KeyCode::KEY_Z, KeyCode::KEY_SPACE, KeyCode::KEY_ENTER];
    typed_on.into_iter().all(|key| keys.contains(key)) && device.physical_path().is_some_and(|path| !path.is_empty())
}

/// The device nodes there are now, each with when it was made.
fn nodes() -> HashMap<PathBuf, Made> {
    let mut found = HashMap::new();
    let Ok(entries) = fs::read_dir("/dev/input") else {
        return found;
    };
    for entry in entries.take(MAX_NODES).flatten() {
        let is_event = entry.file_name().to_str().is_some_and(|name| name.starts_with("event"));
        if let (true, Ok(meta)) = (is_event, entry.metadata()) {
            found.insert(entry.path(), (meta.ctime(), meta.ctime_nsec()));
        }
    }
    found
}

/// Listens to one keyboard until it is unplugged or the player is gone.
fn listen(mut device: Device, path: PathBuf, keys: &SyncSender<Pool>, ended: &Sender<PathBuf>) {
    let mut player_gone = false;
    // Ends when the keyboard does: a reading of one that is gone is an error.
    while !player_gone {
        let Ok(events) = device.fetch_events() else { break };
        for event in events.take(MAX_BATCH) {
            // A press: not the repeats of a key held down, and not its release.
            let EventSummary::Key(_, key, PRESSED) = event.destructure() else {
                continue;
            };
            let Some(pool) = classify(key.code()) else { continue };
            match keys.try_send(pool) {
                // Full: the player is behind, and a clack that came late would
                // be worse than one that did not come.
                Ok(()) | Err(TrySendError::Full(_)) => {}
                Err(TrySendError::Disconnected(_)) => player_gone = true,
            }
        }
    }
    // The watcher looks again at a node whose listener has ended.
    never_mind(ended.send(path), "if the watcher is gone too, the service is stopping");
}

/// Looks at the nodes that are new, and starts a listener for each keyboard
/// among them. Returns how many it started.
fn take_up(
    present: &HashMap<PathBuf, Made>,
    known: &mut HashMap<PathBuf, Made>,
    room: usize,
    keys: &SyncSender<Pool>,
    ended: &Sender<PathBuf>,
) -> usize {
    let mut started: usize = 0;
    for (path, made) in present {
        if known.get(path) == Some(made) {
            continue;
        }
        known.insert(path.clone(), *made);
        if started >= room {
            continue;
        }
        let Ok(device) = Device::open(path) else { continue };
        if !is_keyboard(&device) {
            continue;
        }
        let (path, keys, ended) = (path.clone(), keys.clone(), ended.clone());
        let spawned = thread::Builder::new()
            .name("keyboard".to_owned())
            .spawn(move || listen(device, path, &keys, &ended));
        if spawned.is_ok() {
            started = started.saturating_add(1);
        }
    }
    started
}

/// Listens to every keyboard there is, and to those plugged in later, for as
/// long as the service runs. `listening` is kept at how many there are.
pub fn watch(keys: &SyncSender<Pool>, listening: &Arc<AtomicUsize>) {
    let mut known: HashMap<PathBuf, Made> = HashMap::new();
    let (ended, ends) = mpsc::channel::<PathBuf>();
    let mut listeners: usize = 0;
    // The service's own loop: it has no end but the service's.
    loop {
        for path in ends.try_iter().take(MAX_NODES) {
            forget(&mut known, &path);
            listeners = listeners.saturating_sub(1);
        }
        let present = nodes();
        known.retain(|path, _| present.contains_key(path));
        let room = MAX_KEYBOARDS.saturating_sub(listeners);
        listeners = listeners.saturating_add(take_up(&present, &mut known, room, keys, &ended));
        listening.store(listeners, Ordering::Relaxed);
        thread::sleep(LOOK_EVERY);
    }
}

fn forget(known: &mut HashMap<PathBuf, Made>, path: &Path) {
    known.remove(path);
}
