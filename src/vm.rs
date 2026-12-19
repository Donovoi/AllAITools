//! End-to-end checks run only on a disposable Windows runner with synthetic data.
use crate::{
    R,
    catalog::{Source, TOOLS},
    run::{Job, Stop},
    update::Install,
};
use std::{fs, path::Path, sync::atomic::Ordering, time::Duration};

fn contains_file(folder: &Path, ext: &str) -> bool {
    fs::read_dir(folder).is_ok_and(|files| {
        files.flatten().any(|e| {
            let p = e.path();
            (p.is_file()
                && p.extension().is_some_and(|x| x.eq_ignore_ascii_case(ext))
                && p.metadata().is_ok_and(|m| m.len() > 0))
                || (p.is_dir() && contains_file(&p, ext))
        })
    })
}

#[test]
#[ignore = "disposable Windows VM only, contacts the FTK vendor"]
fn vendor_download() -> R<()> {
    assert_eq!(std::env::var("RUNNER_ENVIRONMENT")?, "github-hosted");
    let setup = crate::vendor::get_ftk(&std::env::temp_dir().join("Exterro VM test"))?;
    fs::write("ftk-location.txt", setup.to_str().unwrap())?;
    Ok(())
}

#[test]
#[ignore = "disposable Windows VM and release package required"]
fn matrix() -> R<()> {
    assert_eq!(std::env::var("RUNNER_ENVIRONMENT")?, "github-hosted");
    let root = std::path::PathBuf::from(std::env::var("AAT_TEST_ROOT")?);
    let samples = root.join("Synthetic input");
    let mut checks = Vec::new();
    let mut failures = 0;
    for t in TOOLS {
        let id = t.id;
        let inst = Install::get(&root, t);
        let mut note = String::new();
        let check = (|| -> R<&'static str> {
            if matches!(id, "xways" | "kape" | "ftk") {
                // These applications never enter the public archive.
                assert!(inst.is_none());
                let mut j = Job {
                    tool: t,
                    root: root.clone(),
                    case: "Missing".into(),
                    input: samples.join("sample.txt").display().to_string(),
                    rule: String::new(),
                    mode: 0,
                    install: None,
                };
                let value = j.run(Stop::default())?;
                if value.ok || !value.text.contains("Install or link") {
                    return Err("Unlinked program did not fail closed".into());
                }
                // A separate helper confirms only the link and launch contract.
                // It never substitutes for an actual vendor program test.
                Install::linked(&root, t, root.join("link-probe.exe"))?;
                j.install = Install::get(&root, t);
                let launched = j.run(Stop::default())?;
                if !launched.ok
                    || !fs::read_to_string(launched.dir.join("received.txt"))?.is_empty()
                {
                    return Err("Local executable link or launch arguments failed".into());
                }
                if id == "ftk" {
                    return Ok(
                        "separate VM verified vendor download, publisher and application window, local link tested separately",
                    );
                }
                return Ok("missing-tool guard and local launch via test double");
            }
            if t.source != Source::Builtin {
                let i = inst.as_ref().ok_or("Missing portable tool")?;
                if i.exe.is_absolute() || crate::hash(&i.path(&root))? != i.hash {
                    return Err("Nonportable or unverified installation".into());
                }
            }
            if id == "rclone" || id == "vol" {
                let mut cmd = crate::hidden(inst.as_ref().unwrap().path(&root));
                cmd.current_dir(&samples);
                let expected = if id == "rclone" {
                    cmd.args([
                        "--tui",
                        "--name",
                        "Synthetic",
                        "--output-dir",
                        ".",
                        "--help",
                    ]);
                    "Launch interactive TUI"
                } else {
                    cmd.args(["--offline", "windows.info", "--help"]);
                    "windows.info"
                };
                let output = cmd.output()?;
                let text = format!(
                    "{}{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                );
                if !output.status.success() || !text.contains(expected) {
                    return Err(format!(
                        "{} help mismatch: {}",
                        output.status,
                        text.chars().take(240).collect::<String>()
                    )
                    .into());
                }
                let mut probe = crate::hidden(inst.as_ref().unwrap().path(&root));
                probe.current_dir(&samples);
                if id == "rclone" {
                    let out = samples.join("diagnostics");
                    let run = probe
                        .args(["--name", "Synthetic", "--collect-logs", "--output-dir"])
                        .arg(&out)
                        .output()?;
                    if !run.status.success() || !contains_file(&out, "gz") {
                        return Err("Local diagnostics did not produce an archive".into());
                    }
                    return Ok("TUI options and local diagnostic archive");
                }
                let run = probe
                    .args(["--offline", "-f", "table.img", "windows.info"])
                    .output()?;
                let report = format!(
                    "{}{}",
                    String::from_utf8_lossy(&run.stdout),
                    String::from_utf8_lossy(&run.stderr)
                )
                .to_lowercase();
                if run.status.success() || !report.contains("unsatisfied") {
                    return Err(format!(
                        "Unexpected response to non-memory image: {}",
                        report.chars().take(300).collect::<String>()
                    )
                    .into());
                }
                return Ok("offline plugin options and rejection of non-memory image");
            }
            if matches!(id, "sqlite" | "timeline" | "wireshark" | "autopsy") {
                // Program windows are checked independently by the VM driver.
                let status = fs::read_to_string(samples.join(format!("{id}.window")))?;
                if !status.starts_with("open ") {
                    return Err(status.into());
                }
                if id == "autopsy" {
                    return Ok("portable application window with private Java runtime");
                }
                if id == "wireshark" {
                    return Ok("opened test PCAP with name resolution disabled");
                }
                return Ok("window opened");
            }
            let (mode, input) = match id {
                "chats" => (0, "conversations.json"),
                "hash" | "yara" => (0, "sample.txt"),
                "agentdfir" => (0, "demo.zip"),
                "trace" => (2, "trace"),
                "doubleagent" => (0, "profile"),
                "agenttrace" => (0, "data.jsonl"),
                "heap" => (0, "demo.heapsnapshot"),
                "llm" | "velo" => (0, ""),
                "modelaudit" | "fickling" | "picklescan" => (0, "sample.pkl"),
                "aleapp" => (0, "android.zip"),
                "ileapp" => (0, "ios.zip"),
                "hindsight" | "mister" => (0, "chrome"),
                "tsk" => (0, "table.img"),
                "chainsaw" | "evtxecmd" | "hayabusa" => (0, "events"),
                "rea" => (1, "sample.txt"),
                "floss" => (0, "sample.exe"),
                "exif" | "c2pa" => (0, "pixel.png"),
                _ => return Err(format!("Add a fixture for {id}").into()),
            };
            let job = Job {
                root: root.clone(),
                tool: t,
                case: "VM".into(),
                input: samples.join(input).display().to_string(),
                rule: samples.join("demo.yar").display().to_string(),
                mode,
                install: inst.clone(),
            };
            let stop = Stop::default();
            let timeout = stop.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(100));
                timeout.store(true, Ordering::Relaxed)
            });
            let result = job.run(stop)?;
            if id == "rea" {
                crate::rea::export(&root, inst.as_ref().unwrap())?;
            }
            let d = &result.dir;
            let text = result.text.to_lowercase();
            if id == "c2pa"
                && (text.contains("no claim")
                    || text.contains("no manifest")
                    || text.contains("jumbf")
                    || text.contains("no c2pa"))
            {
                return Ok("unsigned PNG detected");
            }
            let found = match id {
                "chats" => text.contains("forensic_sample") && d.join("timesketch.jsonl").is_file(),
                "hash" => text.contains(&crate::hash(&samples.join(input))?),
                "yara" => text.contains("demonstration"),
                "agentdfir" => d.join("case.adfir").exists() && text.contains("chatgpt"),
                "trace" => {
                    d.join("working-copy/analysis_results.json").is_file()
                        && !samples.join("trace/analysis_results.json").exists()
                }
                "doubleagent" => contains_file(d, "gz"),
                "agenttrace" => d.join("report.json").is_file() && d.join("report.md").is_file(),
                "heap" => d.join("conversation_threads.json").is_file(),
                "llm" => d.join("evidence/timeline.json").is_file(),
                "velo" => text.contains("windows."),
                "modelaudit" => text.contains("bytes_scanned"),
                "hindsight" => contains_file(d, "sqlite"),
                "mister" => contains_file(&d.join("reports"), "json"),
                "aleapp" | "ileapp" => contains_file(d, "html"),
                "tsk" => text.contains("partition table"),
                "chainsaw" => {
                    text.contains("allaitoolsvm") || text.contains("allaitools synthetic")
                }
                "evtxecmd" | "hayabusa" => contains_file(d, "csv"),
                "rea" => text.contains("forensic_sample"),
                "floss" => text.contains("static strings") || text.contains("!this program"),
                "exif" => text.contains("imagewidth") || text.contains("image width"),
                _ => true,
            };
            if !result.ok || !found {
                let tail = result
                    .text
                    .chars()
                    .rev()
                    .take(660)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<String>();
                return Err(format!("exit_ok={}, output_ok={found}. {tail}", result.ok).into());
            }
            Ok("synthetic input or local inventory")
        })();
        let status = match check {
            Ok(s) => s,
            Err(e) => {
                failures += 1;
                note = e.to_string();
                "FAILED"
            }
        };
        println!("CHECK {id}: {status} {note}");
        println!("::notice::Checked {id} - {status}");
        checks.push(serde_json::json!({"id":id,"tool":t.name,"version":inst.as_ref().map(|v|&v.version),"check":status}));
    }
    assert_eq!(checks.len(), 34);
    crate::write_json(&root.join("vm.json"), &checks)?;
    assert_eq!(failures, 0);
    Ok(())
}
