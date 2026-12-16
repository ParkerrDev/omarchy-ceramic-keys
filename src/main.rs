//! ceramickeys: typing sounds for a Wayland desktop. The command, and the
//! service behind it.
//!
//! ```text
//! ceramickeys on | off | toggle    the sounds, now and at every login
//! ceramickeys volume [0-100]       how loud; with no number, says
//! ceramickeys status               whether it runs, and what it hears
//! ceramickeys run                  the service itself (systemd runs this)
//! ```

mod files;
mod keys;
mod panel;
mod sound;

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail, ensure};
use ceramickeys::Pool;
use ceramickeys::never_mind;
use ceramickeys::pack::Picker;
use ceramickeys::settings::Settings;
use sound::{Decoded, Output, Pools};

const UNIT: &str = "ceramickeys.service";
/// While the sound is at rest there is nothing to wait for but a key.
const AT_REST: Duration = Duration::from_secs(3600);
/// Key presses that may wait for the player. More than these are late, and
/// are not played.
const WAITING: usize = 32;
const STATUS_EVERY: Duration = Duration::from_secs(5);
const SETTINGS_EVERY: Duration = Duration::from_secs(1);
const USAGE: &str = "ceramickeys on | off | toggle | volume [0-100] | output [NAME | default] | status | panel [outputs] | preview key|space|enter | run";

/// Where things are.
struct Places {
    settings: PathBuf,
    sounds: PathBuf,
    status: PathBuf,
}

fn folder(variable: &str, under_home: &str) -> Result<PathBuf> {
    if let Some(set) = env::var_os(variable).filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(set));
    }
    let home = env::var_os("HOME").context("HOME is not set")?;
    Ok(PathBuf::from(home).join(under_home))
}

fn places() -> Result<Places> {
    let runtime = env::var_os("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR is not set")?;
    Ok(Places {
        settings: folder("XDG_CONFIG_HOME", ".config")?.join("ceramickeys/config.toml"),
        sounds: folder("XDG_DATA_HOME", ".local/share")?.join("ceramickeys/pack/keyboardsounds"),
        status: PathBuf::from(runtime).join("ceramickeys/status"),
    })
}

fn read_settings(places: &Places) -> Result<Settings> {
    match files::text(&places.settings) {
        Ok(text) => Ok(Settings::parse(&text)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(error) => Err(error).with_context(|| format!("reading {}", places.settings.display())),
    }
}

/// The service: the samples, the settings as they stand, and the speakers
/// while somebody is typing.
struct Service {
    places: Places,
    decoded: Vec<Decoded>,
    settings: Settings,
    settings_from: Option<SystemTime>,
    settings_looked: Instant,
    trouble: String,
    pools: Pools,
    picker: Picker,
    output: Option<Output>,
    listening: Arc<AtomicUsize>,
    played: u64,
    /// Whether a key was pressed since the sound was last put to rest.
    awake: bool,
    status_at: Instant,
}

impl Service {
    fn new(places: Places, decoded: Vec<Decoded>, listening: Arc<AtomicUsize>) -> Service {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1, |now| now.as_secs() ^ u64::from(now.subsec_nanos()));
        let mut service = Service {
            places,
            decoded,
            settings: Settings::default(),
            settings_from: None,
            settings_looked: Instant::now(),
            trouble: String::new(),
            pools: Pools::default(),
            picker: Picker::new(seed),
            output: None,
            listening,
            played: 0,
            awake: false,
            status_at: Instant::now(),
        };
        service.take_settings();
        service
    }

    /// Reads the settings file, and keeps the settings it had if the file
    /// has something wrong with it (the status says what).
    fn take_settings(&mut self) {
        self.settings_from = fs::metadata(&self.places.settings).and_then(|meta| meta.modified()).ok();
        match read_settings(&self.places) {
            Ok(settings) => {
                // Another length of cycle, or another output, is another stream:
                // opened at the next key.
                if settings.buffer != self.settings.buffer || settings.output != self.settings.output {
                    self.output = None;
                }
                self.settings = settings;
                self.trouble.clear();
            }
            Err(error) => self.trouble = format!("{error:#}"),
        }
        self.pools = Pools::fill(&self.decoded, &self.settings);
        self.picker.forget();
    }

    /// Takes the settings again when the file has changed, looking at most
    /// once a second.
    fn follow_settings(&mut self) {
        if self.settings_looked.elapsed() < SETTINGS_EVERY {
            return;
        }
        self.settings_looked = Instant::now();
        let now = fs::metadata(&self.places.settings).and_then(|meta| meta.modified()).ok();
        if now != self.settings_from {
            self.take_settings();
        }
    }

    fn clack(&mut self, pool: Pool) {
        // An output whose device went away is opened anew, as is one that was
        // never opened or was closed for a change of settings.
        if self.output.as_ref().is_none_or(Output::lost) {
            match Output::open(self.settings.buffer, &self.settings.output) {
                Ok(output) => self.output = Some(output),
                Err(error) => {
                    self.output = None;
                    self.trouble = format!("no sound output: {error:#}");
                    return;
                }
            }
        }
        let Some(place) = self.picker.pick(pool, self.pools.len(pool)) else {
            return;
        };
        if let (Some(output), Some((sample, volume))) = (&mut self.output, self.pools.at(pool, place, &self.decoded)) {
            let woken = output.strike(sample, self.settings.volume * volume);
            self.played = self.played.saturating_add(1);
            // The click is on its way. If the sound has moved to or from
            // Bluetooth while this one rested, the next is opened to suit.
            if woken && output.out_of_date() {
                self.output = None;
            }
        }
    }

    /// How long to wait for a key before putting the sound to rest.
    fn patience(&self) -> Duration {
        if self.awake {
            Duration::from_secs(u64::from(self.settings.stay_ready.max(1)))
        } else {
            AT_REST
        }
    }

    /// Writes what `ceramickeys status` shows. How many keys, never which.
    fn write_status(&mut self) {
        self.status_at = Instant::now();
        let output = self
            .output
            .as_ref()
            .map_or_else(|| "not opened yet (it is, at the first key)".to_owned(), Output::describe);
        let cut = self.decoded.iter().map(|sample| sample.cut_ms).fold(0.0_f32, f32::max);
        let trouble = if self.trouble.is_empty() {
            String::new()
        } else {
            format!("trouble: {}\n", self.trouble)
        };
        let text = format!(
            "keyboards: {}\nclacks so far: {}\nsamples: {} for letters, {} for the big keys, {} for space; \
             up to {cut:.1} ms of quiet cut from their fronts\n\
             volume: {:.0}%\noutput: {output}\n{trouble}",
            self.listening.load(Ordering::Relaxed),
            self.played,
            self.pools.len(Pool::Letters),
            self.pools.len(Pool::Big),
            self.pools.len(Pool::Space),
            self.settings.volume * 100.0,
        );
        let folder = self.places.status.parent().map_or(Ok(()), fs::create_dir_all);
        never_mind(
            folder.and_then(|()| files::publish(&self.places.status, &text)),
            "a status that cannot be written is not a reason to stop the sounds",
        );
    }

    /// Plays for every key press, for as long as the service runs.
    fn play(&mut self, presses: &Receiver<Pool>) -> Result<()> {
        // Device discovery may take longer than the first status write.
        // Give it one reporting interval, while playing immediately. Never
        // wait for a key or the hour-long idle timeout to correct the count.
        let mut starting = true;
        loop {
            let wait = if starting {
                STATUS_EVERY.saturating_sub(self.status_at.elapsed())
            } else {
                self.patience()
            };
            match presses.recv_timeout(wait) {
                Ok(pool) => {
                    // The first key after adjusting sound should use the new
                    // settings, even when the stream was asleep.
                    self.follow_settings();
                    self.clack(pool);
                    self.awake = true;
                }
                Err(RecvTimeoutError::Timeout) if starting => {}
                Err(RecvTimeoutError::Timeout) => {
                    if let Some(output) = &mut self.output {
                        output.rest();
                    }
                    self.awake = false;
                    self.write_status();
                }
                Err(RecvTimeoutError::Disconnected) => bail!("the keyboards are no longer watched"),
            }
            if self.status_at.elapsed() >= STATUS_EVERY || (starting && self.listening.load(Ordering::Relaxed) > 0) {
                starting = false;
                self.write_status();
            }
        }
    }
}

/// Audition one sample using the configured output without opening any keyboard.
fn preview(kind: &str) -> Result<()> {
    let group = match kind {
        "key" => Pool::Letters,
        "space" => Pool::Space,
        "enter" => Pool::Big,
        _ => bail!("choose key, space or enter"),
    };
    let paths = places()?;
    let settings = read_settings(&paths)?;
    let (samples, _) = sound::load(&paths.sounds)?;
    let pools = Pools::fill(&samples, &settings);
    let seed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let mut picker = Picker::new(u64::from(seed.subsec_nanos()));
    let index = picker.pick(group, pools.len(group)).context("no samples in this group")?;
    let (sample, gain) = pools.at(group, index, &samples).context("missing sample")?;
    let mut output = Output::open(settings.buffer, &settings.output)?;
    output.strike(sample, settings.volume * gain);
    // Leave time for the short sample and the output buffer to drain.
    thread::sleep(Duration::from_millis(450));
    ensure!(!output.lost(), "audio output disconnected");
    Ok(())
}

fn run() -> Result<()> {
    let places = places()?;
    let (decoded, problems) = sound::load(&places.sounds)?;
    for problem in &problems {
        writeln!(io::stderr().lock(), "ceramickeys: left out {problem}")?;
    }
    ensure!(!decoded.is_empty(), "there is no sound file in {}", places.sounds.display());
    // systemd supplies the runtime directory and removes it on stop.
    // The shell watches only this empty marker, never the status payload.
    never_mind(
        fs::File::create_new(places.status.with_file_name("active")).map(drop),
        "the bar also checks systemd when opened",
    );
    let listening = Arc::new(AtomicUsize::new(0));
    let (keys, presses) = mpsc::sync_channel::<Pool>(WAITING);
    let watched = Arc::clone(&listening);
    thread::Builder::new()
        .name("keyboards".to_owned())
        .spawn(move || keys::watch(&keys, &watched))?;
    Service::new(places, decoded, listening).play(&presses)
}

fn systemctl(arguments: &[&str]) -> Result<bool> {
    let status = Command::new("systemctl")
        .arg("--user")
        .args(arguments)
        .status()
        .context("running systemctl")?;
    Ok(status.success())
}

fn switch(on: bool) -> Result<()> {
    let verb = if on { "enable" } else { "disable" };
    ensure!(
        systemctl(&[verb, "--now", "--quiet", UNIT])?,
        "systemctl could not {verb} {UNIT} (is it installed? ./install.sh)"
    );
    let said = if on { "Typing sounds on" } else { "Typing sounds off" };
    never_mind(
        Command::new("notify-send").args(["-t", "2000", said]).status(),
        "a word on screen where something shows one; the switch is made either way",
    );
    writeln!(io::stdout().lock(), "{said}")?;
    Ok(())
}

fn status() -> Result<()> {
    let places = places()?;
    let mut out = io::stdout().lock();
    if systemctl(&["is-active", "--quiet", UNIT])? {
        writeln!(out, "on")?;
        match files::text(&places.status) {
            Ok(text) => write!(out, "{text}")?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    } else {
        writeln!(out, "off")?;
    }
    Ok(())
}

/// Which output plays the clicks: says, or sets it by a part of its name.
fn output(wanted: Option<&str>) -> Result<()> {
    if wanted == Some("default") {
        return panel::change("output", "".into());
    }
    let (names, usual) = sound::outputs()?;
    let mut out = io::stdout().lock();
    let Some(wanted) = wanted else {
        let settings = read_settings(&places()?)?;
        let now = if settings.output.is_empty() {
            format!("wherever everything else does (now: {usual})")
        } else {
            settings.output.clone()
        };
        writeln!(out, "the clicks play on: {now}\nthe outputs there are:")?;
        for name in &names {
            writeln!(out, "  {name}")?;
        }
        writeln!(
            out,
            "ceramickeys output PART-OF-A-NAME puts them on one; ceramickeys output default takes that back"
        )?;
        return Ok(());
    };
    let part = wanted.to_lowercase();
    ensure!(!part.is_empty() && !wanted.contains(char::is_control), "invalid output name");
    let found = names
        .iter()
        .find(|name| *name == wanted)
        .or_else(|| names.iter().find(|name| name.to_lowercase().contains(&part)));
    let found = found.with_context(|| format!("no output has {wanted:?} in its name: {}", names.join(", ")))?;
    panel::change("output", wanted.into())?;
    writeln!(out, "the clicks play on: {found}")?;
    Ok(())
}

fn volume(wanted: Option<&str>) -> Result<()> {
    let Some(wanted) = wanted else {
        writeln!(io::stdout().lock(), "{:.0}", read_settings(&places()?)?.volume * 100.0)?;
        return Ok(());
    };
    let percent: u8 = wanted
        .parse()
        .ok()
        .filter(|percent| *percent <= 100)
        .with_context(|| format!("{wanted} is not a number from 0 to 100"))?;
    panel::change("volume", (f64::from(percent) / 100.0).into())?;
    writeln!(io::stdout().lock(), "{percent}")?;
    Ok(())
}

fn command(arguments: &[String]) -> Result<()> {
    let mut words = arguments.iter().map(String::as_str);
    match (words.next(), words.next(), words.next()) {
        (Some("run"), None, None) => run(),
        (Some("preview"), Some(kind), None) => preview(kind),
        (Some("on"), None, None) => switch(true),
        (Some("off"), None, None) => switch(false),
        (Some("toggle"), None, None) => switch(!systemctl(&["is-active", "--quiet", UNIT])?),
        (Some("status"), None, None) => status(),
        (Some("panel"), None, None) => panel::show(false),
        (Some("panel"), Some("outputs"), None) => panel::show(true),
        (Some("volume"), wanted, None) => volume(wanted),
        (Some("output"), wanted, None) => output(wanted),
        _ => bail!("usage: {USAGE}"),
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).take(4).collect();
    match command(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            never_mind(
                writeln!(io::stderr().lock(), "ceramickeys: {error:#}"),
                "nothing more can be done about a stderr that is closed",
            );
            ExitCode::FAILURE
        }
    }
}
