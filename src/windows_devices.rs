//! Windows endpoint metadata and a persistent last physical output.
use std::{fs, io, path::Path};
use windows::{
    Win32::{
        Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, PKEY_AudioEndpoint_FormFactor},
        System::Com::{
            CLSCTX_ALL, CoCreateInstance, STGM_READ,
            StructuredStorage::{PropVariantClear, PropVariantToUInt32},
        },
    },
    core::HSTRING,
};
pub struct Metadata(IMMDeviceEnumerator);
impl Metadata {
    pub fn open() -> windows::core::Result<Self> {
        Ok(Self(unsafe {
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?
        }))
    }
    pub fn form_factor(&self, id: &str) -> windows::core::Result<u32> {
        unsafe {
            let d = self.0.GetDevice(&HSTRING::from(id))?;
            let store = d.OpenPropertyStore(STGM_READ)?;
            let mut property = store.GetValue(&PKEY_AudioEndpoint_FormFactor)?;
            let result = PropVariantToUInt32(&property);
            PropVariantClear(&mut property)?;
            result
        }
    }
}
/// Windows' documented form-factor categories rather than manufacturer names.
/// Only use the friendly label as a fallback if the driver lacks metadata.
pub fn rank(form: Option<u32>, label: &str) -> u8 {
    match form {
        Some(3 | 5 | 6) => 0, // headphones, headset, handset
        Some(1) => 1,         // speakers
        Some(2) => 2,         // line out
        Some(9) => 3,         // HDMI/DisplayPort
        Some(7 | 8) => 4,     // digital pass-through/SPDIF
        _ => {
            let name = label.to_lowercase();
            if [
                "headphone",
                "headset",
                "auricular",
                "audífono",
                "audifono",
                "earbud",
            ]
            .iter()
            .any(|s| name.contains(s))
            {
                0
            } else if ["speaker", "altavoz", "altavoces", "bocina"]
                .iter()
                .any(|s| name.contains(s))
            {
                1
            } else if ["hdmi", "displayport", "digital"]
                .iter()
                .any(|s| name.contains(s))
            {
                4
            } else {
                5
            }
        }
    }
}
pub fn remembered(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    serde_json::from_slice::<String>(&bytes)
        .ok()
        .filter(|s| !s.is_empty() && s.len() < 1024)
}
pub fn remember(path: &Path, id: &str) -> io::Result<()> {
    if remembered(path).as_deref() == Some(id) {
        return Ok(());
    }
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("No config directory"))?;
    fs::create_dir_all(parent)?;
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, serde_json::to_vec(id)?)?;
    fs::rename(tmp, path)
}
#[test]
fn rank_uses_metadata_even_with_localized_or_misleading_names() {
    assert!(rank(Some(3), "Any USB device") < rank(Some(1), "Altavoces"));
    assert!(rank(Some(1), "Internal speakers") < rank(Some(9), "NVIDIA"));
    assert!(rank(Some(5), "Casque") < rank(Some(8), "Digital"));
    assert_eq!(rank(Some(9), "Headphones over display"), 3);
    assert_eq!(rank(None, "Auriculares"), 0);
}
#[test]
fn remembered_physical_endpoint_survives_restart_and_can_be_replaced() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let parent =
        std::env::temp_dir().join(format!("soundaven-output-{}-{stamp}", std::process::id()));
    let path = parent.join("windows-output-v1.json");
    assert_eq!(remembered(&path), None);
    remember(&path, "headset-id").unwrap();
    assert_eq!(remembered(&path).as_deref(), Some("headset-id"));
    remember(&path, "speaker-id").unwrap();
    assert_eq!(remembered(&path).as_deref(), Some("speaker-id"));
    fs::remove_file(&path).unwrap();
    fs::remove_dir(&parent).unwrap();
}

/// Match the actual PnP parent, not a mutable/localized endpoint label.
/// Only recognize explicitly supported virtual drivers by verified PnP identity.
pub fn is_soundaven_endpoint(id: &str) -> bool {
    matches_endpoint(id, "ROOT\\SOUNDAVEN_AUDIO", "SoundAvenAudio")
}

pub fn is_vbcable_endpoint(id: &str) -> bool {
    matches_endpoint(id, "VBAudioVACWDM", "VBAudioVACMME")
}

fn matches_endpoint(id: &str, hardware_id: &str, service: &str) -> bool {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        CM_DRP_HARDWAREID, CM_DRP_SERVICE, CM_Get_DevNode_Registry_PropertyW, CM_Get_Parent,
        CM_Locate_DevNodeW, CR_SUCCESS,
    };
    fn property(node: u32, key: u32) -> Vec<String> {
        let mut buffer = [0u16; 1024];
        let mut bytes = (buffer.len() * 2) as u32;
        let mut ty = 0;
        let status = unsafe {
            CM_Get_DevNode_Registry_PropertyW(
                node,
                key,
                &mut ty,
                buffer.as_mut_ptr().cast(),
                &mut bytes,
                0,
            )
        };
        if status != CR_SUCCESS
            || !matches!(ty, 1 | 7)
            || bytes as usize > buffer.len() * 2
            || !bytes.is_multiple_of(2)
        {
            return Vec::new();
        }
        buffer[..bytes as usize / 2]
            .split(|v| *v == 0)
            .filter(|s| !s.is_empty())
            .filter_map(|s| String::from_utf16(s).ok())
            .collect()
    }

    // MMDevice endpoint IDs correspond to software device instances.
    let instance: Vec<u16> = format!("SWD\\MMDEVAPI\\{id}")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut node = 0;
    if unsafe { CM_Locate_DevNodeW(&mut node, instance.as_ptr(), 0) } != CR_SUCCESS {
        return false;
    }
    for _ in 0..8 {
        let ids = property(node, CM_DRP_HARDWAREID);
        let services = property(node, CM_DRP_SERVICE);
        if ids.iter().any(|s| s.eq_ignore_ascii_case(hardware_id))
            && services.iter().any(|s| s.eq_ignore_ascii_case(service))
        {
            return true;
        }
        let mut parent = 0;
        if unsafe { CM_Get_Parent(&mut parent, node, 0) } != CR_SUCCESS || parent == node {
            break;
        }
        node = parent;
    }
    false
}
