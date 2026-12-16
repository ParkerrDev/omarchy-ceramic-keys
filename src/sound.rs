//! The sound: the pack's samples, made ready once and kept in memory, and the
//! way out to the speakers.
//!
//! Everything here is arranged so that a click is heard as soon after its key
//! as the machine can manage:
//!
//! - Each sample is decoded when the service starts, brought to the form the
//!   output takes (48 kHz, two channels) and has the quiet before its click
//!   cut off. Nothing is decoded, converted or copied when a key is pressed.
//! - The output is a stream to `PipeWire` itself, with a cycle of a few dozen
//!   frames, and the samples are mixed in its own callback, on a thread the
//!   system is asked to run in real time.
//! - A key press reaches that callback through a queue that never waits, and
//!   is in the very next cycle.
//! - The stream stays ready between bursts of typing, and is only put to rest
//!   after minutes without a key.

use std::fs;
use std::io::Cursor;
use std::num::NonZero;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use anyhow::{Context, Result, ensure};
use ceramickeys::pack::lead_in;
use ceramickeys::settings::Settings;
use ceramickeys::{Pool, never_mind};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, ErrorKind, HostId, InterfaceType, StreamConfig};
use rodio::Decoder;
use rodio::source::UniformSourceIterator;

/// More files than this in the folder are not read.
const MAX_FILES: usize = 256;
/// Reject samples longer than about ten seconds.
const MAX_LENGTH: usize = 1_000_000;
const MAX_INPUT: usize = 4 * 1024 * 1024;
/// At most 32 MiB of decoded audio per pack, measured in f32 values.
const MAX_VALUES: usize = 32 * 1024 * 1024 / size_of::<f32>();
const KINDS: [&str; 4] = ["mp3", "wav", "ogg", "flac"];
/// The form every sample is brought to, and the output is opened in.
const RATE: u32 = 48_000;
const CHANNELS: u16 = 2;
/// Clicks that may sound at once. A new one beyond these is not played.
const VOICES: usize = 24;
/// Clicks that may wait for the next cycle.
const WAITING: usize = 64;
/// More outputs than this are not looked through.
const MAX_OUTPUTS: usize = 64;
/// The cycle over Bluetooth. The link to the headphones is itself a tenth of
/// a second or two behind, a hundred times what a short cycle gains, and a
/// short cycle only makes the link's own work harder.
const OVER_BLUETOOTH: u32 = 1024;

/// One file of the pack, ready to play.
pub struct Decoded {
    pub file: String,
    data: Arc<[f32]>,
    /// The quiet that was cut from its front, in milliseconds.
    pub cut_ms: f32,
}

fn decode(path: &Path, file: String, room: usize) -> Result<Decoded> {
    let bytes = crate::files::read(path, MAX_INPUT)?;
    let decoder = Decoder::try_from(Cursor::new(bytes))?;
    let (channels, rate) = (
        NonZero::new(CHANNELS).context("no channels")?,
        NonZero::new(RATE).context("no rate")?,
    );
    // Whatever the file's own rate and channels are, it is played as these.
    let limit = room.min(MAX_LENGTH);
    let mut data = Vec::new();
    let count = limit.saturating_add(1);
    data.try_reserve_exact(count)?;
    data.extend(UniformSourceIterator::new(decoder, channels, rate).take(count));
    ensure!(data.len() <= limit, "sample exceeds the per-sample or total decoded limit");
    let cut = lead_in(&data, usize::from(CHANNELS), RATE);
    data.drain(..cut.min(data.len()));
    ensure!(!data.is_empty(), "there is no sound in it");
    // Counted in frames, and a frame is 1/48 of a millisecond: small numbers.
    let frames = u16::try_from(cut.checked_div(usize::from(CHANNELS)).unwrap_or(0)).unwrap_or(u16::MAX);
    Ok(Decoded {
        file,
        data: data.into(),
        cut_ms: f32::from(frames) / 48.0,
    })
}

/// Every sound file in a folder, by name, and what was wrong with those that
/// could not be read.
///
/// # Errors
/// When the folder cannot be listed.
pub fn load(folder: &Path) -> Result<(Vec<Decoded>, Vec<String>)> {
    load_with_budget(folder, MAX_VALUES)
}

fn load_with_budget(folder: &Path, mut room: usize) -> Result<(Vec<Decoded>, Vec<String>)> {
    let entries = fs::read_dir(folder).with_context(|| format!("the sound pack is not at {}", folder.display()))?;
    let mut names: Vec<String> = entries
        .take(MAX_FILES)
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| {
            Path::new(name)
                .extension()
                .and_then(|kind| kind.to_str())
                .is_some_and(|kind| KINDS.contains(&kind))
        })
        .collect();
    names.sort();
    let (mut decoded, mut problems) = (Vec::new(), Vec::new());
    for name in names {
        if room == 0 {
            problems.push("decoded pack size limit reached".to_owned());
            break;
        }
        match decode(&folder.join(&name), name.clone(), room) {
            Ok(sample) => {
                room = room.saturating_sub(sample.data.len());
                decoded.push(sample);
            }
            Err(error) => problems.push(format!("{name}: {error}")),
        }
    }
    Ok((decoded, problems))
}

/// A sample in a pool: which of the decoded files, and how loud beside the
/// others.
#[derive(Clone, Copy)]
struct Placed {
    index: usize,
    volume: f32,
}

/// The three pools, as the settings fill them from the decoded files.
#[derive(Default)]
pub struct Pools {
    letters: Vec<Placed>,
    big: Vec<Placed>,
    space: Vec<Placed>,
}

impl Pools {
    #[must_use]
    pub fn fill(decoded: &[Decoded], settings: &Settings) -> Pools {
        let mut pools = Pools::default();
        for (index, sample) in decoded.iter().enumerate() {
            let assignment = settings.assignment(&sample.file);
            let placed = Placed {
                index,
                volume: assignment.volume,
            };
            match assignment.pool {
                Some(Pool::Letters) => pools.letters.push(placed),
                Some(Pool::Big) => pools.big.push(placed),
                Some(Pool::Space) => pools.space.push(placed),
                None => {}
            }
        }
        pools
    }

    fn of(&self, pool: Pool) -> &[Placed] {
        match pool {
            Pool::Letters => &self.letters,
            Pool::Big => &self.big,
            Pool::Space => &self.space,
        }
    }

    #[must_use]
    pub fn len(&self, pool: Pool) -> usize {
        self.of(pool).len()
    }

    /// The decoded sample at a place in a pool, and how loud it is to be.
    #[must_use]
    pub fn at<'a>(&self, pool: Pool, place: usize, decoded: &'a [Decoded]) -> Option<(&'a Decoded, f32)> {
        let placed = self.of(pool).get(place)?;
        Some((decoded.get(placed.index)?, placed.volume))
    }
}

/// A click on its way to the speakers: the sample, and how loud.
struct Strike {
    data: Arc<[f32]>,
    gain: f32,
}

/// A click that is sounding: the sample, how far into it, and how loud.
struct Voice {
    data: Arc<[f32]>,
    at: usize,
    gain: f32,
}

/// What runs in the output's callback, once for every cycle: it takes up the
/// clicks struck since the last cycle and adds every sounding one into the
/// buffer. It waits for nothing, and takes or gives back no memory (a sample
/// is shared with the pack, which outlives every click).
struct Mix {
    struck: rtrb::Consumer<Strike>,
    voices: [Option<Voice>; VOICES],
}

impl Mix {
    fn fill(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        for free in self.voices.iter_mut().filter(|voice| voice.is_none()) {
            let Ok(strike) = self.struck.pop() else { break };
            *free = Some(Voice {
                data: strike.data,
                at: 0,
                gain: strike.gain,
            });
        }
        for slot in &mut self.voices {
            let Some(voice) = slot else { continue };
            let rest = voice.data.get(voice.at..).unwrap_or(&[]);
            for (into, value) in out.iter_mut().zip(rest) {
                *into += value * voice.gain;
            }
            voice.at = voice.at.saturating_add(out.len());
            if voice.at >= voice.data.len() {
                *slot = None;
            }
        }
        for value in out.iter_mut() {
            *value = value.clamp(-1.0, 1.0);
        }
    }
}

/// The name an output goes by, and whether it is reached over Bluetooth.
fn named(device: &cpal::Device) -> (String, bool) {
    device.description().map_or_else(
        |_| ("an output with no name".to_owned(), false),
        |description| {
            (
                description.name().to_owned(),
                matches!(description.interface_type(), InterfaceType::Bluetooth),
            )
        },
    )
}

/// What everything else plays on now: its name, and whether it is Bluetooth.
/// `WirePlumber` is asked, since a stream to "the default output" does not say
/// where it leads. Where it cannot be asked, the answer is that nobody knows.
fn usual() -> (String, bool) {
    let nobody_knows = || ("the default output".to_owned(), false);
    let Ok(asked) = Command::new("wpctl").args(["inspect", "@DEFAULT_AUDIO_SINK@"]).output() else {
        return nobody_knows();
    };
    let text = String::from_utf8_lossy(&asked.stdout);
    let name = text.lines().find_map(|line| line.split_once("node.description = "));
    let Some((_, name)) = name else { return nobody_knows() };
    (name.trim().trim_matches('"').to_owned(), text.contains("bluez5"))
}

/// The names that stand for "wherever the default leads", and are not outputs.
const NOT_OUTPUTS: [&str; 5] = ["default_output", "default_sink", "default_input", "default_source", "unknown"];

fn host() -> (cpal::Host, bool) {
    match cpal::host_from_id(HostId::PipeWire) {
        Ok(host) => (host, true),
        Err(_) => (cpal::default_host(), false),
    }
}

/// The outputs there are, by name, and the name of the one everything else
/// plays on now.
///
/// # Errors
/// When the outputs cannot be listed.
pub fn outputs() -> Result<(Vec<String>, String)> {
    let (host, _) = host();
    let mut names: Vec<String> = host
        .output_devices()?
        .take(MAX_OUTPUTS)
        .map(|device| named(&device).0)
        .filter(|name| !NOT_OUTPUTS.contains(&name.as_str()))
        .collect();
    names.sort();
    names.dedup();
    Ok((names, usual().0))
}

/// The output whose name has `wanted` in it, or the default one when nothing
/// is wanted or nothing is called that. The flag says whether it is the one
/// that was asked for.
fn choose(host: &cpal::Host, wanted: &str) -> Result<(cpal::Device, bool)> {
    let part = wanted.to_lowercase();
    if !part.is_empty()
        && let Ok(devices) = host.output_devices()
        && let Some(device) = devices
            .take(MAX_OUTPUTS)
            .filter_map(|device| {
                let name = named(&device).0;
                name.to_lowercase().contains(&part).then_some((name, device))
            })
            // The picker supplies the full name. Prefer it to a longer
            // name containing the same text, then keep CLI substring matching.
            .min_by_key(|(name, _)| name != wanted)
            .map(|(_, device)| device)
    {
        return Ok((device, true));
    }
    Ok((
        host.default_output_device().context("there is no sound output")?,
        wanted.is_empty(),
    ))
}

/// The way out to the speakers.
pub struct Output {
    stream: cpal::Stream,
    /// Whether it plays wherever everything else does, and whether that was
    /// Bluetooth when it was opened.
    follows: bool,
    bluetooth: bool,
    strikes: rtrb::Producer<Strike>,
    resting: bool,
    lost: Arc<AtomicBool>,
    complaints: Arc<AtomicU32>,
    what: String,
}

impl Output {
    /// Opens a stream to `PipeWire` (or, where there is none, to whatever the
    /// system has) with a cycle of `buffer` frames, on the output whose name
    /// has `wanted` in it, or on the default one.
    ///
    /// # Errors
    /// When there is no output device, or it will not take the stream.
    pub fn open(buffer: u32, wanted: &str) -> Result<Output> {
        let (host, direct) = host();
        let (device, as_asked) = choose(&host, wanted)?;
        let follows = wanted.is_empty() || !as_asked;
        let (name, bluetooth) = if follows { usual() } else { named(&device) };
        let buffer = if bluetooth { buffer.max(OVER_BLUETOOTH) } else { buffer };
        let (strikes, struck) = rtrb::RingBuffer::new(WAITING);
        let mut mix = Mix {
            struck,
            voices: std::array::from_fn(|_| None),
        };
        let (lost, complaints) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)));
        let (lost_there, complaints_there) = (Arc::clone(&lost), Arc::clone(&complaints));
        let config = StreamConfig {
            channels: CHANNELS,
            sample_rate: RATE,
            buffer_size: BufferSize::Fixed(buffer),
        };
        let stream = device.build_output_stream(
            config,
            move |out: &mut [f32], _: &cpal::OutputCallbackInfo| mix.fill(out),
            move |error: cpal::Error| {
                complaints_there.fetch_add(1, Ordering::Relaxed);
                if matches!(
                    error.kind(),
                    ErrorKind::DeviceNotAvailable | ErrorKind::HostUnavailable | ErrorKind::DeviceChanged
                ) {
                    lost_there.store(true, Ordering::Relaxed);
                }
            },
            None,
        )?;
        stream.play()?;
        let path = if direct { "PipeWire" } else { "the system's own sound" };
        let mut what = format!(
            "{name}, through {path}, {buffer} frames a cycle ({:.1} ms)",
            f64::from(buffer) / 48.0
        );
        if bluetooth {
            what.push_str(
                "\n        it is Bluetooth: the link to it is itself a tenth of a second or two behind, which \
                 nothing here can shorten.\n        `ceramickeys output` can put the clicks on another output",
            );
        }
        if !as_asked {
            what.push_str("\n        the output asked for is not there, so this one is used");
        }
        Ok(Output {
            stream,
            follows,
            bluetooth,
            strikes,
            resting: false,
            lost,
            complaints,
            what,
        })
    }

    /// Whether what everything else plays on has changed its kind (to or from
    /// Bluetooth) since this was opened to follow it: the cycle that suits one
    /// does not suit the other, and the stream is to be opened anew.
    #[must_use]
    pub fn out_of_date(&self) -> bool {
        self.follows && usual().1 != self.bluetooth
    }

    /// Starts a sample sounding in the next cycle, over whatever is sounding.
    /// Says whether the stream had to be woken for it.
    pub fn strike(&mut self, sample: &Decoded, gain: f32) -> bool {
        let woken = self.resting;
        if self.resting {
            self.resting = self.stream.play().is_err();
        }
        never_mind(
            self.strikes.push(Strike {
                data: Arc::clone(&sample.data),
                gain,
            }),
            "a click that finds the queue full would be late, and is not played",
        );
        woken
    }

    /// Nobody has typed for a while: the stream is put to rest, so that the
    /// sound card can sleep. The next click wakes it.
    pub fn rest(&mut self) {
        if !self.resting {
            self.resting = self.stream.pause().is_ok();
        }
    }

    /// Whether the device went away, and the stream has to be opened anew.
    #[must_use]
    pub fn lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    /// What the output is, for `ceramickeys status`.
    #[must_use]
    pub fn describe(&self) -> String {
        let state = if self.resting { ", at rest" } else { "" };
        match self.complaints.load(Ordering::Relaxed) {
            0 => format!("{}{state}", self.what),
            complaints => format!("{}{state}; it has complained {complaints} times", self.what),
        }
    }
}

#[cfg(test)]
mod limits {
    use super::*;

    #[test]
    fn samples_share_one_decoded_budget() -> Result<()> {
        let folder = tempfile::tempdir()?;
        // Two frames of signed 16-bit stereo at 48 kHz.
        let mut wav = b"RIFF\x2c\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0".to_vec();
        wav.extend_from_slice(b"\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data\x08\0\0\0");
        wav.extend_from_slice(&[0x10; 8]);
        for name in ["a.wav", "b.wav"] {
            fs::write(folder.path().join(name), &wav)?;
        }
        let (samples, problems) = load_with_budget(folder.path(), 6)?;
        assert_eq!(samples.len(), 1);
        assert_eq!(problems.len(), 1);
        assert!(problems.iter().any(|p| p.contains("decoded limit")));
        let (samples, problems) = load_with_budget(folder.path(), 8)?;
        assert_eq!(samples.len(), 2);
        assert_eq!(problems, Vec::<String>::new());
        Ok(())
    }
}
