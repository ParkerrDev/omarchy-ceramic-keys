//! The settings file, `~/.config/ceramickeys/config.toml`.
//!
//! ```toml
//! # How loud, from 0 to 1. Ceramic Keys' own default.
//! volume = 0.18
//!
//! # How short the sound's cycle is, in frames at 48 kHz: 64 is 1.3 ms. Smaller
//! # is sooner after the key; larger is kinder to a machine that crackles.
//! buffer = 64
//!
//! # How long after the last key the sound stays ready, in seconds: the first
//! # key after longer than this is a little late while the sound card wakes.
//! stay_ready = 300
//!
//! # Which output plays the clicks, by a part of its name (`ceramickeys output`
//! # lists them). Without this line it is the one everything else plays on.
//! output = "Built-in"
//!
//! # A sample moved to another pool ("letters", "big", "space" or "off"), or
//! # made quieter beside the others.
//! [samples."key12.mp3"]
//! pool = "letters"
//! volume = 0.8
//! ```

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Pool;
use crate::pack::{Assignment, default_assignment};

/// Ceramic Keys' own master volume.
pub const DEFAULT_VOLUME: f32 = 0.18;
/// The sound's cycle, in frames at 48 kHz: 1.3 ms.
pub const DEFAULT_BUFFER: u32 = 64;
/// What `PipeWire` takes for a cycle.
pub const BUFFERS: core::ops::RangeInclusive<u32> = 32..=2048;
/// Seconds the sound stays ready after the last key.
pub const DEFAULT_STAY_READY: u32 = 300;
/// A day: longer than that is for ever.
pub const MAX_STAY_READY: u32 = 86_400;
/// More samples than this in the file is a mistake, not a sound pack.
pub const MAX_SAMPLES: usize = 256;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum SettingsError {
    #[error("the settings are not valid TOML: {0}")]
    Toml(String),
    #[error("volume is {0}, and has to be from 0 to 1")]
    Volume(f32),
    #[error("buffer is {0}, and has to be from 32 to 2048")]
    Buffer(u32),
    #[error("stay_ready is {0} seconds, and a day (86400) is the most")]
    StayReady(u32),
    #[error("the name of the output is {0} characters long, and 128 is the most")]
    OutputName(usize),
    #[error("the volume of {0} is {1}, and has to be from 0 to 1")]
    SampleVolume(String, f32),
    #[error("the pool of {0} is \"{1}\", and has to be letters, big, space or off")]
    PoolName(String, String),
    #[error("{0} samples are named, and {MAX_SAMPLES} is the most")]
    TooMany(usize),
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SampleSetting {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pool: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<f32>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(default = "default_volume")]
    pub volume: f32,
    #[serde(default = "default_buffer")]
    pub buffer: u32,
    #[serde(default = "default_stay_ready")]
    pub stay_ready: u32,
    /// A part of the name of the output to play on; empty for the default.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub output: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub samples: BTreeMap<String, SampleSetting>,
}

fn default_volume() -> f32 {
    DEFAULT_VOLUME
}

fn default_buffer() -> u32 {
    DEFAULT_BUFFER
}

fn default_stay_ready() -> u32 {
    DEFAULT_STAY_READY
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            volume: DEFAULT_VOLUME,
            buffer: DEFAULT_BUFFER,
            stay_ready: DEFAULT_STAY_READY,
            output: String::new(),
            samples: BTreeMap::new(),
        }
    }
}

fn in_range(volume: f32) -> bool {
    (0.0..=1.0).contains(&volume)
}

impl Settings {
    /// The settings a file's text gives. An empty file gives the defaults.
    ///
    /// # Errors
    /// When the text is not TOML, names something that is not a setting, or
    /// gives a volume or a pool that cannot be.
    pub fn parse(text: &str) -> Result<Settings, SettingsError> {
        let settings: Settings = toml::from_str(text).map_err(|error| SettingsError::Toml(error.message().to_owned()))?;
        settings.checked()
    }

    fn checked(self) -> Result<Settings, SettingsError> {
        if !in_range(self.volume) {
            return Err(SettingsError::Volume(self.volume));
        }
        if !BUFFERS.contains(&self.buffer) {
            return Err(SettingsError::Buffer(self.buffer));
        }
        if self.stay_ready > MAX_STAY_READY {
            return Err(SettingsError::StayReady(self.stay_ready));
        }
        if self.output.chars().count() > 128 {
            return Err(SettingsError::OutputName(self.output.chars().count()));
        }
        if self.samples.len() > MAX_SAMPLES {
            return Err(SettingsError::TooMany(self.samples.len()));
        }
        for (file, sample) in &self.samples {
            if let Some(volume) = sample.volume
                && !in_range(volume)
            {
                return Err(SettingsError::SampleVolume(file.clone(), volume));
            }
            if let Some(pool) = &sample.pool
                && pool != "off"
                && Pool::from_name(pool).is_none()
            {
                return Err(SettingsError::PoolName(file.clone(), pool.clone()));
            }
        }
        Ok(self)
    }

    /// Where a sample stands: as Ceramic Keys has it, unless the file says
    /// otherwise.
    #[must_use]
    pub fn assignment(&self, file: &str) -> Assignment {
        let mut assignment = default_assignment(file);
        if let Some(sample) = self.samples.get(file) {
            if let Some(pool) = &sample.pool {
                assignment.pool = Pool::from_name(pool);
            }
            if let Some(volume) = sample.volume {
                assignment.volume = volume;
            }
        }
        assignment
    }

    /// These settings as the text of a file.
    ///
    /// # Errors
    /// When something in them cannot be: a volume that is not from 0 to 1, say.
    pub fn text(self) -> Result<String, SettingsError> {
        let settings = self.checked()?;
        let body = toml::to_string(&settings).map_err(|error| SettingsError::Toml(error.to_string()))?;
        Ok(format!(
            "# ceramickeys: typing sounds. `ceramickeys volume` and `ceramickeys output` write this\n\
             # file; README.md says what each line is. volume is from 0 to 1 (Ceramic Keys' own\n\
             # default is {DEFAULT_VOLUME}).\n{body}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_file_is_ceramic_keys_as_it_comes() {
        let settings = Settings::parse("").unwrap_or_default();
        assert_eq!(settings, Settings::default());
        assert_eq!((settings.buffer, settings.stay_ready), (64, 300));
        let own = Settings::parse("buffer = 128\nstay_ready = 0").unwrap_or_default();
        assert_eq!((own.buffer, own.stay_ready), (128, 0));
        assert_eq!(settings.assignment("key03.mp3").pool, Some(Pool::Letters));
        assert_eq!(settings.assignment("key13.mp3").pool, None);
    }

    #[test]
    fn a_sample_moved_and_made_quieter() {
        let text = "volume = 0.3\n[samples.\"key12.mp3\"]\npool = \"letters\"\nvolume = 0.5\n\
                    [samples.\"key01.mp3\"]\npool = \"off\"\n";
        let settings = Settings::parse(text).unwrap_or_default();
        assert!((settings.volume - 0.3).abs() < f32::EPSILON);
        let moved = settings.assignment("key12.mp3");
        assert_eq!(moved.pool, Some(Pool::Letters));
        assert!((moved.volume - 0.5).abs() < f32::EPSILON);
        assert_eq!(settings.assignment("key01.mp3").pool, None);
        // One the file does not name is as it was.
        assert_eq!(settings.assignment("space01.mp3").pool, Some(Pool::Space));
    }

    #[test]
    fn what_cannot_be_is_refused_with_its_reason() {
        assert_eq!(Settings::parse("volume = 1.5"), Err(SettingsError::Volume(1.5)));
        assert_eq!(Settings::parse("volume = -0.1"), Err(SettingsError::Volume(-0.1)));
        assert_eq!(
            Settings::parse("[samples.\"a.mp3\"]\nvolume = 2.0"),
            Err(SettingsError::SampleVolume("a.mp3".to_owned(), 2.0))
        );
        assert_eq!(
            Settings::parse("[samples.\"a.mp3\"]\npool = \"loud\""),
            Err(SettingsError::PoolName("a.mp3".to_owned(), "loud".to_owned()))
        );
        assert_eq!(Settings::parse("buffer = 16"), Err(SettingsError::Buffer(16)));
        assert_eq!(Settings::parse("buffer = 4096"), Err(SettingsError::Buffer(4096)));
        assert_eq!(Settings::parse("stay_ready = 100000"), Err(SettingsError::StayReady(100_000)));
        assert!(matches!(Settings::parse("volume = "), Err(SettingsError::Toml(_))));
        assert!(matches!(Settings::parse("loudness = 3"), Err(SettingsError::Toml(_))));
    }

    #[test]
    fn a_new_volume_is_written_and_read_back() {
        let text = "[samples.\"key12.mp3\"]\npool = \"letters\"\n";
        let mut settings = Settings::parse(text).unwrap_or_default();
        settings.volume = 0.25;
        settings.output = "Built-in".to_owned();
        let written = settings.text().unwrap_or_default();
        let read = Settings::parse(&written).unwrap_or_default();
        assert!((read.volume - 0.25).abs() < f32::EPSILON);
        assert_eq!(read.output, "Built-in");
        assert_eq!(read.assignment("key12.mp3").pool, Some(Pool::Letters));
        let loud = Settings {
            volume: 7.0,
            ..Settings::default()
        };
        assert_eq!(loud.text(), Err(SettingsError::Volume(7.0)));
        // With no output named, none is written, and the default is what is read.
        let plain = Settings::default().text().unwrap_or_default();
        assert!(!plain.lines().any(|line| line.starts_with("output")));
        assert_eq!(Settings::parse("").unwrap_or_default().output, "");
    }
}
