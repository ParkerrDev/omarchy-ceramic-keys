//! One snapshot for Omarchy. Only opening the output picker needs `PipeWire`.

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;

use crate::{UNIT, folder, places, read_settings, sound};

#[derive(Serialize)]
struct Panel {
    installed: bool,
    running: bool,
    preview: bool,
    volume: u8,
    output: String,
    devices: Option<Vec<String>>,
}

fn running() -> Result<bool> {
    let status = Command::new("systemctl")
        .args(["--user", "is-active", "--quiet", UNIT])
        .status()?;
    match status.code() {
        Some(0) => Ok(true),
        Some(3 | 4) => Ok(false),
        _ => bail!("could not query the Ceramic Keys user service"),
    }
}

pub(super) fn show(list_outputs: bool) -> Result<()> {
    let paths = places()?;
    let settings = read_settings(&paths)?;
    let unit = folder("XDG_CONFIG_HOME", ".config")?.join("systemd/user").join(UNIT);
    let installed = unit.is_file() && paths.sounds.is_dir();
    let devices = if installed && list_outputs {
        sound::outputs().ok().map(|(mut names, _)| {
            names.retain(|name| {
                !name.is_empty() && name != "default" && name.chars().count() <= 128 && !name.contains(char::is_control)
            });
            names
        })
    } else {
        None
    };
    let panel = Panel {
        installed,
        preview: true,
        running: installed && running()?,
        volume: format!("{:.0}", settings.volume * 100.0).parse()?,
        output: settings.output,
        devices,
    };
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &panel)?;
    writeln!(out)?;
    Ok(())
}

/// Preserve sample overrides, comments and manually tuned stream settings.
/// Publish a complete file in one rename, including when the config is a link.
pub(super) fn change(key: &str, value: toml_edit::Value) -> Result<()> {
    save(&places()?.settings, key, value)
}

fn save(file: &Path, key: &str, mut value: toml_edit::Value) -> Result<()> {
    let path = if file.is_symlink() {
        file.canonicalize()?
    } else {
        file.to_owned()
    };
    let parent = path.parent().context("missing settings directory")?;
    fs::create_dir_all(parent)?;
    let mut doc = match crate::files::text(&path) {
        Ok(text) => {
            ceramickeys::settings::Settings::parse(&text)?;
            text.parse::<toml_edit::DocumentMut>()?
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => toml_edit::DocumentMut::new(),
        Err(error) => return Err(error.into()),
    };
    if let Some(previous) = doc.get_mut(key).and_then(toml_edit::Item::as_value_mut) {
        *value.decor_mut() = previous.decor().clone();
        *previous = value;
    } else {
        doc.insert(key, toml_edit::Item::Value(value));
    }
    let text = doc.to_string();
    ensure!(text.len() <= crate::files::TEXT_LIMIT, "settings are too large");
    ceramickeys::settings::Settings::parse(&text)?;
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    if let Ok(metadata) = fs::metadata(&path) {
        staged.as_file().set_permissions(metadata.permissions())?;
    }
    staged.write_all(text.as_bytes())?;
    staged.persist(&path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceramickeys::settings::Settings;

    #[test]
    fn preserves_comments_link_and_local_tuning() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("user.toml");
        let link = dir.path().join("config.toml");
        let original = "# Headphones\nvolume = 0.18 # quiet\nbuffer = 256\n[samples.'a.wav']\nvolume = 0.4\n";
        fs::write(&file, original)?;
        std::os::unix::fs::symlink(&file, &link)?;
        save(&link, "volume", 0.32.into())?;
        assert!(link.is_symlink());
        assert_eq!(fs::read_to_string(&file)?, original.replace("0.18", "0.32"));
        let name = "Built-in \"Stereo\" <img src='file:///none'>";
        save(&link, "output", name.into())?;
        let settings = Settings::parse(&fs::read_to_string(&file)?)?;
        assert_eq!(settings.output, name);
        assert_eq!(settings.buffer, 256);
        assert_eq!(settings.samples.get("a.wav").and_then(|s| s.volume), Some(0.4));
        Ok(())
    }

    #[test]
    fn refuses_to_overwrite_bad_settings_or_publish_bad_values() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("config.toml");
        let bad = "volume = 3.2\n";
        fs::write(&file, bad)?;
        assert!(save(&file, "volume", 0.5.into()).is_err());
        assert_eq!(fs::read_to_string(&file)?, bad);
        fs::remove_file(&file)?;
        assert!(save(&file, "output", "x".repeat(129).into()).is_err());
        assert!(!file.exists());
        Ok(())
    }
}
