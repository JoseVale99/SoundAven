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
    let mut custom = bank.clone();
    for k in factory().keys() {
        custom.remove(k);
    }
    let p = file();
    fs::create_dir_all(p.parent().unwrap())?;
    let tmp = p.with_extension("tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(&custom)?)?;
    fs::rename(tmp, p)?;
    Ok(bank)
}
