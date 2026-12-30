use super::{Settings, path};
use std::{collections::BTreeMap, fs, io};
pub type Bank = BTreeMap<String, Settings>;
pub fn is_factory(name: &str) -> bool {
    static FACTORY: std::sync::LazyLock<Bank> = std::sync::LazyLock::new(factory);
    FACTORY.contains_key(name)
}
pub fn factory() -> Bank {
    let mut bank = Bank::new();
    for (name, gain, fx, pre) in [
        ("Flat", [0; 10], [0; 5], 0),
        (
            "Music",
            [2, 2, 1, 0, -1, 0, 1, 2, 2, 1],
            [28, 8, 24, 18, 35],
            -5,
        ),
        (
            "Cinema",
            [3, 3, 2, 0, -1, 1, 2, 1, 2, 1],
            [22, 20, 55, 30, 40],
            -7,
        ),
        (
            "Voice",
            [-6, -4, -2, 0, 0, 1, 3, 2, 0, 0],
            [20, 0, 0, 28, 0],
            -4,
        ),
        (
            "Gaming",
            [0, 1, -1, -2, 0, 2, 3, 3, 1, 0],
            [30, 5, 44, 24, 10],
            -6,
        ),
        (
            "Deep Bass",
            [5, 4, 2, 0, -1, 0, 0, 1, 1, 0],
            [8, 0, 10, 12, 48],
            -8,
        ),
        (
            "Acoustic",
            [-1, 0, 1, 1, 0, 1, 2, 1, 2, 2],
            [12, 14, 20, 5, 0],
            -4,
        ),
        (
            "Rock",
            [2, 3, 1, -1, -2, 0, 2, 3, 2, 1],
            [21, 6, 20, 18, 18],
            -5,
        ),
        (
            "Electronic",
            [4, 3, 1, -1, -2, -1, 0, 2, 3, 2],
            [15, 10, 40, 16, 26],
            -6,
        ),
        (
            "Night",
            [-5, -4, -2, 0, 1, 2, 2, 0, -2, -3],
            [10, 0, 0, 70, 0],
            -6,
        ),
        (
            "Jazz",
            [0, 1, 2, 1, 0, -1, 1, 2, 1, 0],
            [14, 12, 24, 5, 10],
            -4,
        ),
        (
            "Classical",
            [0, 1, 0, 0, -1, 0, 1, 1, 2, 2],
            [8, 18, 30, 0, 0],
            -4,
        ),
    ] {
        bank.insert(
            name.into(),
            Settings {
                gain: timbryx_dsp::Gains::Ten(gain),
                fx,
                pre,
                ..Default::default()
            },
        );
    }
    bank
}
fn file() -> std::path::PathBuf {
    path().with_file_name("presets-v1.json")
}
pub fn read() -> io::Result<Bank> {
    let mut bank = factory();
    if file().try_exists()? {
        let saved: Bank = serde_json::from_slice(&fs::read(file())?)?;
        for (k, v) in saved {
            if !v.valid() || k.trim().is_empty() || bank.insert(k, v).is_some() {
                return Err(io::Error::other("Invalid preset library"));
            }
        }
    }
    Ok(bank)
}
pub fn save(name: &str, s: Settings) -> io::Result<Bank> {
    let mut bank = read()?;
    if name.trim().is_empty() || factory().contains_key(name) || !s.valid() {
        return Err(io::Error::other("Invalid preset"));
    }
    bank.insert(name.into(), s);
    write_bank(&bank)?;
    Ok(bank)
}
fn write_bank(bank: &Bank) -> io::Result<()> {
    let custom: Bank = bank
        .iter()
        .filter(|(name, _)| !is_factory(name))
        .map(|(n, v)| (n.clone(), *v))
        .collect();
    let p = file();
    fs::create_dir_all(p.parent().unwrap())?;
    let tmp = p.with_extension("tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(&custom)?)?;
    fs::rename(tmp, p)
}
pub fn delete(name: &str) -> io::Result<Bank> {
    if is_factory(name) {
        return Err(io::Error::other("Included presets cannot be removed"));
    }
    let mut bank = read()?;
    if bank.remove(name).is_none() {
        return Err(io::Error::other("Preset not found"));
    }
    write_bank(&bank)?;
    Ok(bank)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SharedProfile {
    format: String,
    version: u32,
    name: String,
    settings: Settings,
}

#[derive(Debug, Clone)]
pub enum Transfer {
    Imported(String, Bank),
    Exported,
    Cancelled,
}

const MAX_PROFILE_BYTES: u64 = 64 * 1024;
fn valid_shared_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 48 && !name.chars().any(char::is_control)
}

fn decode_shared(path: &std::path::Path) -> io::Result<SharedProfile> {
    use std::io::Read;
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_PROFILE_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_PROFILE_BYTES {
        return Err(io::Error::other("Profile file too large"));
    }
    let profile: SharedProfile = serde_json::from_slice(&bytes)?;
    if profile.format != "soundaven-profile"
        || profile.version != 1
        || !valid_shared_name(&profile.name)
        || !profile.settings.valid()
    {
        return Err(io::Error::other("Invalid or unsupported SoundAven profile"));
    }
    Ok(profile)
}

fn unique_name(base: &str, bank: &Bank) -> String {
    let base = base.trim();
    if !bank.contains_key(base) {
        return base.into();
    }
    for n in 2.. {
        let suffix = format!(" ({n})");
        let prefix: String = base.chars().take(48 - suffix.chars().count()).collect();
        let name = format!("{prefix}{suffix}");
        if !bank.contains_key(&name) {
            return name;
        }
    }
    unreachable!()
}

pub fn import_file(path: &std::path::Path) -> io::Result<Transfer> {
    let profile = decode_shared(path)?;
    let bank = read()?;
    let name = unique_name(&profile.name, &bank);
    let bank = save(&name, profile.settings)?;
    Ok(Transfer::Imported(name, bank))
}

pub fn export_file(
    path: &std::path::Path,
    name: String,
    settings: Settings,
) -> io::Result<Transfer> {
    use std::io::Write;
    if !valid_shared_name(&name) || !settings.valid() {
        return Err(io::Error::other("Invalid profile"));
    }
    let item = SharedProfile {
        format: "soundaven-profile".into(),
        version: 1,
        name,
        settings,
    };
    let bytes = serde_json::to_vec_pretty(&item)?;
    // The Save dialog confirms the chosen target. Write to a new adjacent
    // file, then replace atomically; never follow a target symlink.
    if fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(io::Error::other("Cannot export to a symbolic link"));
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let tmp = path.with_file_name(format!(".soundaven-{}-{stamp}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let result = file
        .write_all(&bytes)
        .and_then(|_| file.sync_all())
        .and_then(|_| {
            drop(file);
            fs::rename(&tmp, path)
        });
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result?;
    Ok(Transfer::Exported)
}
