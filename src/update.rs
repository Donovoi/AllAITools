use crate::{
    R,
    catalog::{Source, Tool, UV},
    hash, hidden, write_json,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::Duration,
};

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Install {
    pub version: String,
    pub exe: PathBuf,
    pub hash: String,
    pub release: u64,
    pub asset: String,
    pub managed: bool,
}
impl Install {
    pub fn path(&self, root: &Path) -> PathBuf {
        root.join(&self.exe)
    }
    pub fn get(root: &Path, t: &Tool) -> Option<Self> {
        let item: Self = serde_json::from_slice(
            &fs::read(root.join("Tools").join(t.id).join("active.json")).ok()?,
        )
        .ok()?;
        if !item.path(root).is_file() {
            return None;
        }
        Some(item)
    }
    pub fn save(&self, root: &Path, t: &Tool) -> R<()> {
        let dir = root.join("Tools").join(t.id);
        fs::create_dir_all(&dir)?;
        write_json(&dir.join("active.json"), self)
    }
    pub fn linked(root: &Path, t: &Tool, path: PathBuf) -> R<()> {
        let extension = if t.exe.ends_with(".py") {
            "py"
        } else if t.id == "rea" {
            "mjs"
        } else {
            "exe"
        };
        if !path.is_file()
            || !path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case(extension))
        {
            return Err(format!("Select an existing .{extension} file").into());
        }
        Self {
            version: "Linked".into(),
            hash: hash(&path)?,
            exe: path,
            release: 0,
            asset: String::new(),
            managed: false,
        }
        .save(root, t)
    }
}
#[derive(Deserialize)]
struct Release {
    id: u64,
    tag_name: String,
    prerelease: bool,
    draft: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
    size: u64,
}
pub struct Client {
    http: ureq::Agent,
}
const GB: u64 = 1024 * 1024 * 1024;
impl Client {
    pub fn new() -> R<Self> {
        let http = ureq::AgentBuilder::new()
            .user_agent(concat!(
                "AllAITools/",
                env!("CARGO_PKG_VERSION"),
                " Windows"
            ))
            .tls_connector(Arc::new(native_tls::TlsConnector::new()?))
            .https_only(true)
            .timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(50))
            .build();
        Ok(Self { http })
    }
    fn get(&self, url: &str) -> R<Box<dyn Read + Send + Sync>> {
        let res = self.http.get(url).call().map_err(|e| match e {
            ureq::Error::Status(403, _) => {
                "Access denied or GitHub API rate limit reached. Retry later.".to_string()
            }
            _ => format!("Could not retrieve {url} — {e}"),
        })?;
        Ok(res.into_reader())
    }
    pub(crate) fn download(&self, url: &str, file: &Path, expected: &str, size: u64) -> R<()> {
        if expected.len() != 64 || !expected.bytes().all(|c| c.is_ascii_hexdigit()) || size > GB {
            return Err("Missing digest or package too large".into());
        }
        let mut rdr = BufReader::new(self.get(url)?);
        let mut f = File::create_new(file)?;
        let mut sha = Sha256::new();
        let mut buf = [0u8; 65536];
        let mut total = 0;
        loop {
            let n = rdr.read(&mut buf)?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > GB {
                return Err("Download exceeds 1 GiB".into());
            }
            sha.update(&buf[..n]);
            f.write_all(&buf[..n])?;
        }
        if (size != 0 && total != size)
            || !format!("{:x}", sha.finalize()).eq_ignore_ascii_case(expected)
        {
            return Err("Release size or SHA-256 mismatch. Package rejected.".into());
        }
        Ok(())
    }
    pub fn update(&self, root: &Path, t: &Tool) -> R<String> {
        if !t.managed() {
            return Err("This entry uses a local installation.".into());
        }
        let url = format!(
            "https://api.github.com/repos/{}/releases?per_page=15",
            t.repo
        );
        let releases: Vec<Release> =
            serde_json::from_reader(self.get(&url)?.take(12 * 1024 * 1024))?;
        if t.id == "doubleagent"
            && releases.is_empty()
            && Install::get(root, t).is_some_and(|v| v.managed)
        {
            return Ok("Bundled build available. Upstream has no binary release yet.".into());
        }
        let r = releases
            .iter()
            .find(|r| {
                !r.draft
                    && (!r.prerelease || (t.id == "rclone" && r.tag_name.starts_with("nightly-")))
            })
            .ok_or("No compatible release published. Link a local build instead.")?;
        let v = version(&r.tag_name)?;
        let (asset, identity) = match t.source {
            Source::Github(pattern) => {
                let a = select(&r.assets, pattern, v)?;
                let digest = a
                    .digest
                    .as_deref()
                    .and_then(|s| s.strip_prefix("sha256:"))
                    .or_else(|| {
                        // Legacy asset, SHA256SUMS in the v3.13.1 upstream release notes.
                        (t.id == "sqlite" && v == "3.13.1").then_some(
                            "22375e275ec42d96de1d3b8e9ea4ed86d2a3505c4d0ffcbd1af67aa4003e5e4d",
                        )
                    })
                    .ok_or("No upstream SHA-256 for this release. Link a verified local build.")?;
                if !a
                    .browser_download_url
                    .starts_with(&format!("https://github.com/{}/releases/download/", t.repo))
                {
                    return Err("Unexpected release URL".into());
                }
                (Some(a), digest.to_string())
            }
            _ => (None, r.tag_name.clone()),
        };
        if let Some(prior) = Install::get(root, t).filter(|x| x.managed) {
            if prior.release > r.id {
                return Err("Refusing an older release. Kept installed version.".into());
            }
            if prior.release == r.id
                && prior.asset == identity
                && prior.path(root).is_file()
                && hash(&prior.path(root))? == prior.hash
            {
                return Ok(format!("{} is current", prior.version));
            }
        }
        let home = root.join("Tools").join(t.id);
        fs::create_dir_all(&home)?;
        let dst = home.join(format!(
            "{}-{}",
            r.id,
            chrono::Utc::now().timestamp_millis()
        ));
        fs::create_dir(&dst)?;
        let result = (|| -> R<Install> {
            let path = match t.source {
                Source::Github(_) => {
                    let a = asset.unwrap();
                    let zip = dst.join("release.download");
                    self.download(&a.browser_download_url, &zip, &identity, a.size)?;
                    let exe = t.exe.replace("{v}", v);
                    let path = if a.name.ends_with(".zip") {
                        extract(&zip, &dst, &exe)?
                    } else if a.name.ends_with(".gz") {
                        let p = dst.join(exe);
                        let mut w = File::create_new(&p)?;
                        if io::copy(
                            &mut flate2::read::GzDecoder::new(File::open(&zip)?).take(GB + 1),
                            &mut w,
                        )? > GB
                        {
                            return Err("Expanded file too large".into());
                        }
                        p
                    } else {
                        let p = dst.join(exe);
                        fs::rename(&zip, &p)?;
                        p
                    };
                    if zip.exists() {
                        fs::remove_file(zip)?
                    }
                    path
                }
                Source::Python(name) => {
                    if !v.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
                        return Err("Expected a numbered Python release".into());
                    }
                    if Install::get(root, &UV).is_none() {
                        self.update(root, &UV)?;
                    }
                    let uv = Install::get(root, &UV).ok_or("uv unavailable")?;
                    if hash(&uv.path(root))? != uv.hash {
                        return Err("uv digest changed".into());
                    }
                    let mut cmd = hidden(uv.path(root));
                    cmd.current_dir(&dst)
                        .env("UV_PYTHON_INSTALL_DIR", root.join("Tools/uv/python"))
                        .env("UV_CACHE_DIR", root.join("Tools/uv/cache"))
                        .env("UV_TOOL_DIR", dst.join("env"))
                        .env("UV_TOOL_BIN_DIR", dst.join("bin"))
                        .env("UV_NO_MODIFY_PATH", "1")
                        .args([
                            "--no-config",
                            "tool",
                            "install",
                            "--no-build",
                            "--managed-python",
                            "--python",
                            "3.12",
                            "--no-progress",
                            &format!("{name}=={v}"),
                        ]);
                    checked(&mut cmd)?;
                    dst.join("bin").join(t.exe)
                }
                Source::Rea => {
                    let node = self.node(root)?;
                    let npm = node
                        .parent()
                        .unwrap()
                        .join("node_modules/npm/bin/npm-cli.js");
                    let mut cmd = hidden(&node);
                    cmd.current_dir(&dst)
                        .arg(npm)
                        .args([
                            "install",
                            "--ignore-scripts",
                            "--no-audit",
                            "--no-fund",
                            "--no-progress",
                            "--registry=https://registry.npmjs.org",
                            "--cache",
                        ])
                        .arg(home.join("cache"))
                        .arg("--prefix")
                        .arg(&dst)
                        .arg(format!("rea-agents@{v}"));
                    checked(&mut cmd)?;
                    dst.join("node_modules/rea-agents/scripts/rea.mjs")
                }
                _ => unreachable!(),
            };
            if !path.is_file() {
                return Err(format!("Missing expected program {}", t.exe).into());
            }
            let i = Install {
                exe: path.strip_prefix(root)?.to_owned(),
                version: r.tag_name.clone(),
                hash: hash(&path)?,
                release: r.id,
                asset: identity,
                managed: true,
            };
            write_json(&dst.join("install.json"), &i)?;
            i.save(root, t)?;
            Ok(i)
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(&dst);
        }
        Ok(format!("Installed {}", result?.version))
    }
    fn node(&self, root: &Path) -> R<PathBuf> {
        let d = root.join("Tools/rea/runtime");
        let p = d.join("node-v24.24.0-win-x64/node.exe");
        if p.exists() && fs::read_to_string(d.join("verified.sha256")).ok() == Some(hash(&p)?) {
            return Ok(p);
        }
        let tmp = d.with_file_name(format!("runtime-{}", chrono::Utc::now().timestamp_millis()));
        fs::create_dir_all(&tmp)?;
        let package = tmp.join("node.zip");
        self.download(
            "https://nodejs.org/dist/v24.24.0/node-v24.24.0-win-x64.zip",
            &package,
            "97cde0e6f2bfc44422cdb37ea507ca06f257b8bd70852ee532d44684e46561fc",
            0,
        )?;
        let node = extract(&package, &tmp, "node.exe")?;
        fs::remove_file(package)?;
        fs::write(tmp.join("verified.sha256"), hash(&node)?)?;
        fs::rename(tmp, d)?;
        Ok(p)
    }
}
fn version(tag: &str) -> R<&str> {
    let v = tag
        .strip_prefix("rea-agents-")
        .or_else(|| tag.strip_prefix("sleuthkit-"))
        .or_else(|| tag.strip_prefix('v'))
        .unwrap_or(tag);
    if v.is_empty()
        || v.len() > 80
        || !v
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
        || v.contains("..")
    {
        return Err("Unexpected release tag".into());
    }
    Ok(v)
}
fn select<'a>(assets: &'a [Asset], pattern: &str, v: &str) -> R<&'a Asset> {
    let name = pattern.replace("{v}", v);
    let mut it = assets.iter().filter(|a| {
        if let Some(s) = name.strip_prefix('*') {
            a.name.starts_with("yara-") && a.name.ends_with(s)
        } else {
            a.name.eq_ignore_ascii_case(&name)
        }
    });
    let a = it.next().ok_or(format!(
        "No matching Windows release asset ({name}). Link a local build."
    ))?;
    if it.next().is_some() {
        return Err("More than one matching binary".into());
    }
    Ok(a)
}
pub(crate) fn extract(file: &Path, dir: &Path, exe: &str) -> R<PathBuf> {
    let mut z = zip::ZipArchive::new(File::open(file)?)?;
    if z.len() > 60000 {
        return Err("Too many ZIP entries".into());
    }
    let mut candidates = vec![];
    let mut remaining = 3 * GB;
    for i in 0..z.len() {
        let mut member = z.by_index(i)?;
        let rel = member.enclosed_name().ok_or("Invalid archive path")?;
        if member.is_symlink()
            || rel.components().any(|c| {
                !matches!(c, std::path::Component::Normal(_))
                    || c.as_os_str().to_string_lossy().contains(':')
                    || c.as_os_str().to_string_lossy().ends_with([' ', '.'])
            })
        {
            return Err("Unsafe ZIP member".into());
        }
        let dest = dir.join(rel);
        if member.is_dir() {
            fs::create_dir_all(dest)?;
            continue;
        }
        if member.size() > remaining {
            return Err("Archive exceeds size limit".into());
        }
        fs::create_dir_all(dest.parent().unwrap())?;
        let bytes = io::copy(
            &mut member.by_ref().take(remaining + 1),
            &mut File::create_new(&dest)?,
        )?;
        if bytes > remaining || bytes != member.size() {
            return Err("Invalid ZIP size".into());
        }
        remaining -= bytes;
        if dest
            .file_name()
            .is_some_and(|a| a.eq_ignore_ascii_case(exe))
        {
            candidates.push(dest)
        }
    }
    candidates
        .into_iter()
        .min_by_key(|p| p.components().count())
        .ok_or_else(|| format!("Missing {exe} in release ZIP").into())
}
fn checked(cmd: &mut Command) -> R<()> {
    let p = cmd.output()?;
    if !p.status.success() {
        let msg = String::from_utf8_lossy(&p.stderr);
        return Err(format!(
            "Package setup failed. {}",
            msg.lines()
                .rev()
                .take(8)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("\n")
        )
        .into());
    }
    Ok(())
}
impl Client {
    pub fn launcher(&self, root: &Path) -> R<String> {
        let releases: Vec<Release> = serde_json::from_reader(
            self.get("https://api.github.com/repos/Donovoi/AllAITools/releases?per_page=5")?
                .take(2 * 1024 * 1024),
        )?;
        let Some(r) = releases.iter().find(|r| !r.draft && !r.prerelease) else {
            return Ok("No published release yet".into());
        };
        let parse = |v: &str| -> R<Vec<u32>> {
            let parts = v
                .split('.')
                .map(|s| s.parse::<u32>())
                .collect::<Result<Vec<_>, _>>()?;
            if parts.len() != 3 {
                return Err("Expected a three-part release number".into());
            }
            Ok(parts)
        };
        if parse(version(&r.tag_name)?)? <= parse(env!("CARGO_PKG_VERSION"))? {
            return Ok("Up to date".into());
        }
        let a = select(&r.assets, "AllAITools.exe", "")?;
        if !a
            .browser_download_url
            .starts_with("https://github.com/Donovoi/AllAITools/releases/download/")
        {
            return Err("Unexpected update origin".into());
        }
        let digest = a
            .digest
            .as_deref()
            .and_then(|s| s.strip_prefix("sha256:"))
            .ok_or("Missing SHA-256")?;
        let current = std::env::current_exe()?;
        if current.parent() != Some(root) {
            return Err("Unexpected launcher location".into());
        }
        if hash(&current)? == digest {
            return Ok("Restart to apply update".into());
        }
        let staged = root.join(format!("AllAITools-{}.tmp", std::process::id()));
        let backup = root.join(format!(
            "AllAITools-{}-{}.previous",
            env!("CARGO_PKG_VERSION"),
            chrono::Utc::now().timestamp_millis()
        ));
        if let Err(e) = self.download(&a.browser_download_url, &staged, digest, a.size) {
            let _ = fs::remove_file(&staged);
            return Err(e);
        }
        fs::rename(&current, &backup)?;
        if let Err(e) = fs::rename(&staged, &current) {
            fs::rename(backup, &current)?;
            return Err(e.into());
        }
        Ok(format!(
            "{} ready. Restart AllAITools to apply.",
            r.tag_name
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_patterns() {
        assert!(version("../../a").is_err());
        assert_eq!(version("rea-agents-7.2.0").unwrap(), "7.2.0");
        let assets = [Asset {
            name: "yara-4-win64.zip".into(),
            digest: None,
            size: 1,
            browser_download_url: String::new(),
        }];
        assert!(select(&assets, "*-win64.zip", "4").is_ok());
        assert!(select(&assets, "arm.zip", "4").is_err());
    }
    #[test]
    fn zip_escape() {
        let temp = std::env::temp_dir().join(format!("aat-zip-{}", std::process::id()));
        fs::create_dir_all(&temp).unwrap();
        let f = temp.join("example.zip");
        let mut z = zip::ZipWriter::new(File::create(&f).unwrap());
        z.start_file("../escaped.exe", zip::write::SimpleFileOptions::default())
            .unwrap();
        z.finish().unwrap();
        assert!(extract(&f, &temp, "escaped.exe").is_err());
        fs::remove_dir_all(&temp).unwrap()
    }
}
