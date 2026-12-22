#[cfg(target_os = "windows")]
#[allow(dead_code)]
#[path = "../src/windows_volume.rs"]
mod windows_volume;
fn main() {
    #[cfg(target_os = "windows")]
    {
        use wasapi::{DeviceEnumerator, Direction, SessionState};
        wasapi::initialize_mta().ok().unwrap();
        let enumerator = DeviceEnumerator::new().unwrap();
        let list = enumerator.get_device_collection(Direction::Render).unwrap();
        for d in (&list).into_iter().flatten() {
            let name = d.get_friendlyname().unwrap_or_default();
            if let Ok(id) = d.get_id()
                && let Ok(v) = windows_volume::endpoint(&id)
                && let Ok((scalar, db, mute)) = windows_volume::level(&v)
            {
                println!(
                    "{name} | {:.0}% | {:.2} dB | mute={mute}",
                    scalar * 100.,
                    db
                );
            }
            if let Ok(manager) = d.get_iaudiosessionmanager()
                && let Ok(sessions) = manager.get_audiosessionenumerator()
            {
                for i in 0..sessions.get_count().unwrap_or(0) {
                    if let Ok(s) = sessions.get_session(i)
                        && s.get_state().ok() == Some(SessionState::Active)
                    {
                        println!("  active PID {}", s.get_process_id().unwrap_or(0));
                    }
                }
            }
        }
    }
}
