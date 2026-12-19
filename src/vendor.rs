//! Vendor software that cannot be included in the public archive.
use crate::{
    R,
    catalog::Tool,
    hash, hidden,
    update::{Client, Install, extract},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub const FTK_URL: &str =
    "https://d1kpmuwb7gvu1i.cloudfront.net/8.3/Imager/Exterro_FTK_Imager_8.3.1.6.zip";
const FTK_ZIP_HASH: &str = "32a465df6cda35d4d44e1985ed6b9bbd2f956116b3f365909d1a86931b3aa729";
const FTK_APP_HASH: &str = "15acc0906dc61d635bc89a8d4572b08decbdff25d0088e6b51a9a0d6ff231c62";
pub fn site(id: &str) -> Option<&'static str> {
    Some(match id {
        "ftk" => "https://www.exterro.com/digital-forensics-software/ftk-imager",
        "kape" => {
            "https://www.kroll.com/en/services/cyber/reactive-services/kroll-artifact-parser-and-extractor-kape"
        }
        "xways" => "https://www.x-ways.net/winhex/license.html",
        "wireshark" => "https://www.wireshark.org/download.html",
        "autopsy" => "https://www.autopsy.com/download/",
        _ => return None,
    })
}
pub fn open_site(id: &str) -> R<()> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let url = site(id)
        .ok_or("Unknown download page")?
        .encode_utf16()
        .chain([0])
        .collect::<Vec<_>>();
    // The only destinations come from the fixed HTTPS list above.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            url.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    if result as isize <= 32 {
        return Err("Windows could not open the vendor website.".into());
    }
    Ok(())
}
fn destination(root: &Path, id: &str) -> R<PathBuf> {
    let home = root.join("Tools").join(id);
    fs::create_dir_all(&home)?;
    let stage = home.join(format!(
        "vendor-{}-{}",
        chrono::Utc::now().timestamp_millis(),
        std::process::id()
    ));
    fs::create_dir(&stage)?;
    Ok(stage)
}
pub fn install_archive(root: &Path, t: &Tool, archive: &Path) -> R<String> {
    if !matches!(t.id, "kape" | "xways") {
        return Err("Not a supported vendor ZIP".into());
    }
    if archive.metadata()?.len() > 2 * 1024 * 1024 * 1024 {
        return Err("Vendor ZIP too large".into());
    }
    let dir = destination(root, t.id)?;
    let result = (|| -> R<String> {
        let exe = extract(archive, &dir, t.exe)?;
        let entry = Install {
            version: "Local ZIP".into(),
            exe: exe.strip_prefix(root)?.into(),
            hash: hash(&exe)?,
            release: 0,
            asset: hash(archive)?,
            managed: false,
        };
        entry.save(root, t)?;
        Ok(format!(
            "Installed {} in the portable folder. Verify the executable before running it.\n{}\nSHA-256  {}",
            t.name,
            exe.display(),
            entry.hash
        ))
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&dir);
    }
    result
}
fn powershell() -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()))
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe")
}
fn setup_command(setup: &Path, script: &str) -> std::process::Command {
    let host = powershell();
    let mut c = hidden(&host);
    // Never load PowerShell 7 or user profile modules into Windows PowerShell.
    c.env("PSModulePath", host.parent().unwrap().join("Modules"));
    c.current_dir(setup.parent().unwrap())
        .env("AAT_SETUP", setup)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            script,
        ]);
    c
}
pub fn get_ftk(root: &Path) -> R<PathBuf> {
    let stage = destination(root, "ftk")?;
    let result = (|| -> R<PathBuf> {
        let zip = stage.join("vendor.zip");
        Client::new()?.download(FTK_URL, &zip, FTK_ZIP_HASH, 0)?;
        let setup = extract(&zip, &stage, "Exterro_FTK_Imager_(x64).exe")?;
        fs::remove_file(zip)?;
        let verified=setup_command(&setup,r#"
            $ErrorActionPreference='Stop'
            Import-Module "$PSHOME\Modules\Microsoft.PowerShell.Security\Microsoft.PowerShell.Security.psd1"
            $sig=Get-AuthenticodeSignature -LiteralPath $env:AAT_SETUP
            if($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch 'ACCESSDATA GROUP|Exterro'){exit 1}
        "#).status()?;
        if !verified.success() {
            return Err(
                "FTK signature or publisher verification failed. No installer started.".into(),
            );
        }
        Ok(setup)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&stage);
    }
    result
}
pub fn install_ftk(root: &Path, t: &Tool) -> R<String> {
    if t.id != "ftk" {
        return Err("Unexpected software selection".into());
    }
    let setup = get_ftk(root)?;
    // The genuine wizard owns the license agreement, elevation and destination.
    // Recheck its signature immediately before opening the visible user interface.
    let status=setup_command(&setup,r#"
        $ErrorActionPreference='Stop'
        Import-Module "$PSHOME\Modules\Microsoft.PowerShell.Security\Microsoft.PowerShell.Security.psd1"
        $sig=Get-AuthenticodeSignature -LiteralPath $env:AAT_SETUP
        if($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch 'ACCESSDATA GROUP|Exterro'){exit 1}
        $proc=Start-Process -FilePath $env:AAT_SETUP -WorkingDirectory (Split-Path -LiteralPath $env:AAT_SETUP) -Wait -PassThru
        exit $proc.ExitCode
    "#).status()?;
    if !status.success() {
        return Err(format!("FTK setup cancelled or incomplete ({status}). You can also use Official site or Link local.").into());
    }
    for var in ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"] {
        let Some(base) = std::env::var_os(var) else {
            continue;
        };
        for publisher in ["Exterro", "AccessData"] {
            let p = PathBuf::from(&base)
                .join(publisher)
                .join("FTK Imager")
                .join(t.exe);
            if p.is_file() && hash(&p).is_ok_and(|h| h == FTK_APP_HASH) {
                Install::linked(root, t, p)?;
                return Ok("FTK Imager 8.3.1.6 installed and linked.".into());
            }
        }
    }
    Ok("Setup closed. Use Link local to select the installed FTK Imager.exe if you completed the wizard.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::TOOLS;
    #[test]
    fn downloads_are_allowlisted() {
        assert!(site("unknown").is_none());
        for id in ["kape", "xways", "ftk", "autopsy", "wireshark"] {
            assert!(site(id).unwrap().starts_with("https://"));
        }
    }
    #[test]
    fn relocated_private_zip() -> R<()> {
        let root = std::env::temp_dir().join(format!("aat-private-{}", std::process::id()));
        fs::create_dir(&root)?;
        for id in ["kape", "xways"] {
            let t = TOOLS.iter().find(|t| t.id == id).unwrap();
            let zip = root.join(format!("{id}.zip"));
            let mut z = zip::ZipWriter::new(fs::File::create_new(&zip)?);
            z.start_file(
                format!("vendor/{}", t.exe),
                zip::write::SimpleFileOptions::default(),
            )?;
            std::io::Write::write_all(&mut z, b"test data only")?;
            drop(z.finish()?);
            install_archive(&root, t, &zip)?;
            let i = Install::get(&root, t).unwrap();
            assert!(i.exe.is_relative() && !i.managed);
            assert_eq!(hash(&i.path(&root))?, i.hash);
            assert!(install_archive(&root, t, &root.join("missing")).is_err());
            assert_eq!(Install::get(&root, t).unwrap().exe, i.exe);
        }
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
