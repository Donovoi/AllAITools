use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::Path,
    process::Command,
    sync::atomic::Ordering,
};
pub type R<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub fn hidden(p: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut c = Command::new(p);
    c.creation_flags(0x08000000 | 0x4000);
    c
}
pub fn hash(p: &Path) -> R<String> {
    hash_stoppable(p, None)
}
pub fn hash_stoppable(p: &Path, stop: Option<&crate::run::Stop>) -> R<String> {
    let mut f = File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0; 262144];
    loop {
        if stop.is_some_and(|c| c.load(Ordering::Relaxed)) {
            return Err("Cancelled".into());
        }
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}
pub fn write_json(p: &Path, v: &impl serde::Serialize) -> R<()> {
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    let temp = p.with_extension(format!("{}.tmp", std::process::id()));
    {
        let mut f = File::create(&temp)?;
        f.write_all(&serde_json::to_vec_pretty(v)?)?;
        f.sync_all()?;
    }
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    // Both paths are NUL-terminated and stay alive for the duration of the call.
    if unsafe {
        MoveFileExW(
            wide(&temp).as_ptr(),
            wide(p).as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        let error = std::io::Error::last_os_error();
        let _ = fs::remove_file(temp);
        return Err(error.into());
    }
    Ok(())
}
