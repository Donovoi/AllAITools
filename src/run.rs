use crate::{
    R,
    catalog::{Input, Source, Tool},
    hash, hidden,
    update::Install,
    write_json,
};
use chrono::Utc;
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{BufWriter, Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

pub type Stop = Arc<AtomicBool>;
// TRACE stores analysis_results.json beside its input. Never run it on the
// operator's source tree. Avoid junction cycles and links to unrelated paths.
fn working_copy(source: &Path, dest: &Path, stop: &Stop) -> R<()> {
    use std::os::windows::fs::MetadataExt;
    if source
        .canonicalize()?
        .starts_with(dest.parent().unwrap().canonicalize()?)
        || dest
            .parent()
            .unwrap()
            .canonicalize()?
            .starts_with(source.canonicalize()?)
    {
        return Err("Input and result folders overlap.".into());
    }
    let mut stack = vec![(source.to_path_buf(), dest.to_path_buf())];
    while let Some((from, to)) = stack.pop() {
        if stop.load(Ordering::Relaxed) {
            return Err("Copy cancelled".into());
        }
        let meta = fs::symlink_metadata(&from)?;
        if meta.file_attributes() & 0x400 != 0 {
            return Err("Source contains a reparse point. Supply a plain working copy.".into());
        }
        if meta.is_dir() {
            fs::create_dir(&to)?;
            for item in fs::read_dir(from)? {
                let item = item?;
                stack.push((item.path(), to.join(item.file_name())))
            }
        } else if meta.is_file() {
            fs::copy(from, to)?;
        }
    }
    Ok(())
}
pub fn case_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        && !matches!(s.to_uppercase().as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !(s.len() == 4
            && ["COM", "LPT"].contains(&s[..3].to_uppercase().as_str())
            && s.as_bytes()[3].is_ascii_digit())
}
pub fn local(s: &str) -> bool {
    let p = s.as_bytes();
    p.len() >= 3
        && p[0].is_ascii_alphabetic()
        && p[1] == b':'
        && matches!(p[2], b'/' | b'\\')
        && !s[2..].contains(':')
}
fn verify_path(s: &str, kind: Input) -> R<()> {
    if kind == Input::None {
        return Ok(());
    }
    if !local(s) {
        return Err("Choose a local drive path, such as C:\\Cases\\copy.".into());
    }
    let p = Path::new(s);
    if (kind != Input::File && kind != Input::Rule && p.is_dir())
        || (kind != Input::Folder && p.is_file())
    {
        Ok(())
    } else {
        Err("The selected input is missing or has the wrong type.".into())
    }
}
#[derive(Clone)]
pub struct Job {
    pub root: PathBuf,
    pub tool: &'static Tool,
    pub case: String,
    pub input: String,
    pub rule: String,
    pub mode: usize,
    pub install: Option<Install>,
}
pub struct Outcome {
    pub ok: bool,
    pub dir: PathBuf,
    pub text: String,
}
impl Job {
    #[cfg(test)]
    pub fn run(&self, stop: Stop) -> R<Outcome> {
        self.run_with_folder(stop, |_| {})
    }
    pub fn run_with_folder(&self, stop: Stop, created: impl FnOnce(PathBuf)) -> R<Outcome> {
        if !case_ok(&self.case) {
            return Err(
                "Use up to 64 letters, numbers, hyphens or underscores for the case ID.".into(),
            );
        }
        let (label, kind, template) = self.tool.modes[self.mode];
        verify_path(&self.input, kind)?;
        if kind == Input::Rule {
            verify_path(&self.rule, Input::File)?;
        }
        let start = Utc::now();
        let folder = self.root.join("Cases").join(&self.case);
        let dir = folder.join(format!(
            "{}-{}",
            start.format("%Y%m%d-%H%M%S-%3fZ"),
            self.tool.id
        ));
        if matches!(kind, Input::Folder | Input::Either)
            && Path::new(&self.input).is_dir()
            && dir.to_string_lossy().to_lowercase().starts_with(&format!(
                "{}\\",
                self.input.trim_end_matches(['\\', '/']).to_lowercase()
            ))
        {
            return Err(
                "Choose an input outside the output tree so reports are not scanned recursively."
                    .into(),
            );
        }
        fs::create_dir_all(folder)?;
        fs::create_dir(&dir)?;
        created(dir.clone());
        let out = dir.to_str().ok_or("Unsupported path")?;
        let mut args: Vec<String> = template
            .iter()
            .map(|s| match *s {
                "{in}" => self.input.clone(),
                "{in}/cache2" => Path::new(&self.input).join("cache2").display().to_string(),
                "{rule}" => self.rule.clone(),
                "{case}" => self.case.clone(),
                s => s.replace("{out}", out).replace('/', "\\"),
            })
            .collect();
        if self.tool.id == "trace" && self.mode >= 2 {
            args[1] = dir.join("working-copy").display().to_string()
        }
        if self.tool.id == "agentdfir" && self.mode == 3 {
            args[1] = dir.join("working-copy.adfir").display().to_string()
        }
        let mut manifest = json!({"tool":self.tool.name,"action":label,"case":self.case,"arguments":args,
    "input":if kind==Input::None{""}else{&self.input},"start_utc":start.to_rfc3339(),
    "launcher_version":env!("CARGO_PKG_VERSION"),"program":self.install,"status":"started"});
        let record = dir.join("run.json");
        write_json(&record, &manifest)?;
        let result = if self.tool.source == Source::Builtin {
            self.builtin(&dir, &stop).map(|_| 0)
        } else {
            self.external(&dir, &args, &stop)
        };
        let (ok, summary) = match result {
            Ok(0) => (true, "Completed".to_owned()),
            Ok(n) => {
                manifest["exit_code"] = json!(n);
                (
                    false,
                    format!(
                        "Exited with code {n}. Check the tool report and standard error. Some scanners use nonzero codes for findings."
                    ),
                )
            }
            Err(e) => (false, e.to_string()),
        };
        if ok {
            manifest["exit_code"] = json!(0)
        }
        manifest["status"] = json!(if ok { "completed" } else { "incomplete" });
        manifest["result"] = json!(summary);
        manifest["end_utc"] = json!(Utc::now().to_rfc3339());
        write_json(&record, &manifest)?;
        let mut text = format!("{}  /  {}\n{}\n", self.tool.name, label, summary);
        for file in ["report.txt", "stdout.txt", "stderr.txt"] {
            if let Ok(f) = File::open(dir.join(file)) {
                let mut buf = vec![];
                f.take(24577).read_to_end(&mut buf)?;
                if !buf.is_empty() {
                    text.push_str(&format!("\n{file}\n{}", String::from_utf8_lossy(&buf)));
                    if buf.len() > 24576 {
                        text.push_str(
                            "\n[Preview truncated. Full output saved in the run folder.]\n",
                        )
                    }
                }
            }
        }
        Ok(Outcome { dir, text, ok })
    }
    fn builtin(&self, dir: &Path, stop: &Stop) -> R<()> {
        let path = Path::new(&self.input);
        let mut out = BufWriter::new(File::create_new(dir.join("report.txt"))?);
        let size = path.metadata()?.len();
        if self.tool.id == "hash" {
            let h = crate::hash_stoppable(path, Some(stop))?;
            writeln!(
                out,
                "SHA-256  {h}\nBytes    {size}\nPath     {}",
                path.display()
            )?;
        } else {
            if size > 128 * 1024 * 1024 {
                return Err(
                    "File exceeds the 128 MiB JSON limit. Use a split export or AgentDFIR.".into(),
                );
            }
            let v: Value = serde_json::from_slice(&fs::read(path)?)?;
            let chats = v
                .as_array()
                .ok_or("Expected a ChatGPT conversations JSON array.")?;
            let mut total = 0;
            let mut timeline = BufWriter::new(File::create_new(dir.join("timesketch.jsonl"))?);
            let mut dated = 0;
            for chat in chats {
                if stop.load(Ordering::Relaxed) {
                    return Err("Cancelled".into());
                }
                let Some(mapping) = chat["mapping"].as_object() else {
                    continue;
                };
                writeln!(
                    out,
                    "\n# {}  [{}]",
                    chat["title"].as_str().unwrap_or("Untitled"),
                    chat["id"].as_str().unwrap_or("")
                )?;
                let mut nodes = mapping
                    .iter()
                    .filter(|(_, n)| n["message"].is_object())
                    .collect::<Vec<_>>();
                nodes.sort_by(|a, b| {
                    a.1["message"]["create_time"]
                        .as_f64()
                        .unwrap_or_default()
                        .total_cmp(&b.1["message"]["create_time"].as_f64().unwrap_or_default())
                });
                for (id, node) in nodes {
                    let m = &node["message"];
                    total += 1;
                    if let Some(stamp) = m["create_time"].as_f64()
                        && let Some(dt) = chrono::DateTime::<Utc>::from_timestamp_micros(
                            (stamp * 1e6).round() as i64,
                        )
                    {
                        let role = m["author"]["role"].as_str().unwrap_or("unknown");
                        let content = m["content"]["parts"]
                            .as_array()
                            .map(|p| {
                                p.iter()
                                    .filter_map(Value::as_str)
                                    .collect::<Vec<_>>()
                                    .join("\n")
                            })
                            .unwrap_or_default();
                        let event = json!({"datetime":dt.to_rfc3339(),"timestamp_desc":"ChatGPT message creation",
                         "message":format!("{role} | {content}"),"conversation_id":chat["id"],"title":chat["title"],
                         "role":role,"node_id":id,"parent_id":node["parent"],"message_id":m["id"]});
                        writeln!(timeline, "{event}")?;
                        dated += 1;
                    }
                    writeln!(
                        out,
                        "\n{} | {} | message {} | node {} | parent {}",
                        m["create_time"],
                        m["author"]["role"].as_str().unwrap_or("unknown"),
                        m["id"],
                        id,
                        node["parent"]
                    )?;
                    if let Some(parts) = m["content"]["parts"].as_array() {
                        for p in parts {
                            if let Some(s) = p.as_str() {
                                writeln!(out, "{s}")?
                            } else {
                                writeln!(out, "{p}")?
                            }
                        }
                    } else {
                        writeln!(out, "{}", m["content"])?
                    }
                }
            }
            timeline.flush()?;
            writeln!(
                out,
                "\n{dated} dated messages exported to timesketch.jsonl."
            )?;
            if total == 0 {
                return Err("No ChatGPT message nodes found. Check the export format.".into());
            }
            writeln!(
                out,
                "\n{total} message nodes. Timestamps as recorded. Includes alternate branches."
            )?;
        }
        out.flush()?;
        Ok(())
    }
    fn external(&self, dir: &Path, args: &[String], stop: &Stop) -> R<i32> {
        let inst = self
            .install
            .as_ref()
            .ok_or("Install or link the program first.")?;
        let exe = inst.path(&self.root);
        if hash(&exe)? != inst.hash {
            return Err(
                "The program has changed. Verify it and link it again or reinstall.".into(),
            );
        }
        let interactive = self.tool.id == "rclone";
        let mut cmd = if interactive {
            let mut c = Command::new(&exe);
            c.creation_flags(0x10 | 0x4000);
            c
        } else if exe
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("py"))
        {
            let mut c = if inst.exe.is_relative() {
                let runtime = self.root.join("Tools/python");
                let python = runtime.join("python.exe");
                if hash(&python)? != fs::read_to_string(runtime.join("verified.sha256"))?.trim() {
                    return Err("Portable Python verification failed".into());
                }
                let mut cmd = hidden(python);
                cmd.arg("-I");
                cmd
            } else {
                hidden("python.exe")
            };
            c.args(["-B", "-X", "utf8"]);
            if self.tool.id == "heap" {
                // The upstream main() ignores its second argument and writes beside
                // the script. Call the documented API with the case path explicitly.
                c.args(["-c", "import runpy,sys; f=runpy.run_path(sys.argv[1])['run_analysis']; result=f(sys.argv[2],sys.argv[3]); print(result); sys.exit(1 if result.get('error') else 0)"]);
            }
            c.arg(&exe);
            c
        } else if self.tool.id == "rea" {
            let mut c = if inst.managed {
                let runtime = self.root.join("Tools/rea/runtime");
                let node = runtime.join("node-v24.24.0-win-x64/node.exe");
                if hash(&node)? != fs::read_to_string(runtime.join("verified.sha256"))?.trim() {
                    return Err("Node verification failed".into());
                }
                hidden(node)
            } else {
                hidden("node.exe")
            };
            c.arg(&exe);
            c
        } else if matches!(
            self.tool.id,
            "sqlite" | "timeline" | "autopsy" | "wireshark" | "ftk" | "xways" | "kape"
        ) {
            // A console suppression flag must not suppress the application's GUI.
            Command::new(&exe)
        } else {
            hidden(&exe)
        };
        if (self.tool.id == "trace" && self.mode >= 2)
            || (self.tool.id == "agentdfir" && self.mode == 3)
        {
            working_copy(Path::new(&self.input), Path::new(&args[1]), stop)?;
        }
        cmd.args(args)
            .current_dir(dir)
            .env("AGENTDFIR_HOME", dir.join("agentdfir-home"))
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .env("NO_COLOR", "1");
        if self.tool.id == "hayabusa" {
            cmd.current_dir(exe.parent().unwrap());
        }
        if matches!(self.tool.id, "aleapp" | "ileapp") {
            fs::create_dir(dir.join("reports"))?;
        }
        if self.tool.id == "timeline" && inst.exe.is_relative() {
            let runtime = self.root.join("Tools/dotnet");
            cmd.env("DOTNET_ROOT_X64", &runtime)
                .env("DOTNET_ROOT", &runtime);
        }
        if !interactive {
            cmd.stdin(Stdio::null())
                .stdout(File::create_new(dir.join("stdout.txt"))?)
                .stderr(File::create_new(dir.join("stderr.txt"))?);
        }
        let mut child = cmd.spawn()?;
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(status.code().unwrap_or(-1));
            }
            if stop.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Stopped the launched process. Retained partial results. Check any separate child applications.".into());
            }
            std::thread::sleep(Duration::from_millis(160))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::TOOLS;
    #[test]
    fn path_policy() {
        for s in ["../abc", "a:b", "NUL", "CON", "COM3", "A/B", "🔎"] {
            assert!(!case_ok(s))
        }
        assert!(case_ok("DFIR_2026-19"));
        assert!(!local(r"\\server\share"));
        assert!(local(r"C:\case\f.txt"));
        assert!(!local(r"C:\x:ads"));
    }
    #[test]
    fn branches_and_hash() -> R<()> {
        let root = std::env::temp_dir().join(format!("aat-chat-{}", std::process::id()));
        fs::create_dir_all(&root)?;
        let p = root.join("a {out}.json");
        let data = r#"[{"title":"Test","mapping":{"x":{"message":{"create_time":2,"author":{"role":"assistant"},"content":{"parts":["second"]}}},"y":{"message":{"create_time":1,"author":{"role":"user"},"content":{"parts":["first"]}}}}}]"#;
        fs::write(&p, data)?;
        let mut job = Job {
            tool: &TOOLS[0],
            case: "Test".into(),
            root: root.clone(),
            input: p.display().to_string(),
            rule: String::new(),
            mode: 0,
            install: None,
        };
        let result = job.run(Stop::default())?;
        assert!(
            result.ok && result.text.find("first").unwrap() < result.text.find("second").unwrap()
        );
        assert_eq!(fs::read_to_string(&p)?, data);
        assert!(result.dir.join("run.json").exists());
        assert_eq!(
            fs::read_to_string(result.dir.join("timesketch.jsonl"))?
                .lines()
                .count(),
            2
        );
        fs::write(&p, b"abc")?;
        job.tool = TOOLS.iter().find(|t| t.id == "hash").unwrap();
        assert!(
            job.run(Stop::default())?
                .text
                .contains("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
