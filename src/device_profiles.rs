use std::{collections::BTreeMap, fs, io, path::Path};

pub type Bindings = BTreeMap<String, String>;

pub fn read(path: &Path) -> io::Result<Bindings> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::from),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Bindings::new()),
        Err(e) => Err(e),
    }
}

pub fn write(path: &Path, bindings: &Bindings) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let result =
        fs::write(&tmp, serde_json::to_vec_pretty(bindings)?).and_then(|()| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

#[test]
fn persists_bindings_and_does_not_mistake_bad_data_for_an_empty_file() {
    let dir = std::env::temp_dir().join(format!(
        "soundaven-device-profiles-test-{}",
        std::process::id()
    ));
    let path = dir.join("device-profiles-v1.json");
    let _ = fs::remove_dir_all(&dir);
    assert!(read(&path).unwrap().is_empty());
    let mut bindings = Bindings::from([("alsa.headphones".into(), "Mi música".into())]);
    write(&path, &bindings).unwrap();
    assert_eq!(read(&path).unwrap(), bindings);
    bindings.clear();
    write(&path, &bindings).unwrap();
    assert!(read(&path).unwrap().is_empty());
    fs::write(&path, b"not json").unwrap();
    assert!(read(&path).is_err());
    fs::remove_dir_all(dir).unwrap();
}
