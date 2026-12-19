#![cfg_attr(not(test), windows_subsystem = "windows")]
mod catalog;
mod common;
mod rea;
mod run;
mod update;
mod vendor;
use common::*;
mod gui;
fn main() -> eframe::Result {
    let root = std::env::current_exe()
        .expect("Launcher path")
        .parent()
        .unwrap()
        .to_owned();
    #[cfg(feature = "preview")]
    std::panic::set_hook(Box::new(|e| {
        let _ = std::fs::write(
            std::env::current_exe().unwrap().with_extension("panic"),
            e.to_string(),
        );
    }));
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0i32..64 {
        for x in 0i32..64 {
            let dx = (x - 32).abs();
            let dy = (y - 32).abs();
            let mut color = [18u8, 32, 49, 255];
            if (dx - 20).max(0).pow(2) + (dy - 20).max(0).pow(2) > 144 {
                color = [0; 4]
            }
            for offset in [42, 32, 22] {
                let d = dx + 2 * (y - offset).abs();
                if d <= 25 {
                    color = if d > 18 || offset == 22 {
                        [93, 226, 194, 255]
                    } else {
                        [18, 32, 49, 255]
                    }
                }
            }
            rgba.extend_from_slice(&color)
        }
    }
    let viewport = eframe::egui::ViewportBuilder::default()
        .with_inner_size([1060., 792.])
        .with_min_inner_size([890., 640.])
        .with_icon(eframe::egui::IconData {
            rgba,
            width: 64,
            height: 64,
        });
    #[cfg(feature = "preview")]
    let viewport = viewport.with_position([-3600., -2400.]).with_active(false);
    let o = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let result = eframe::run_native(
        "AllAITools   |   Forensic Workbench",
        o,
        Box::new(move |cc| Ok(Box::new(gui::App::new(cc, root)))),
    );
    if let Err(error) = &result {
        let _ = std::fs::write(
            std::env::current_exe()
                .unwrap()
                .with_extension("startup.log"),
            format!("Could not start the Windows graphics interface. {error:?}"),
        );
    }
    #[cfg(feature = "preview")]
    let _ = std::fs::write(
        std::env::current_exe().unwrap().with_extension("status"),
        format!("{result:?}"),
    );
    result
}
#[cfg(test)]
mod checks {
    use crate::{catalog::*, update::*, *};
    #[test]
    #[ignore = "contact GitHub to install selected tools in the supplied test directory"]
    fn installs() -> R<()> {
        let root = std::path::PathBuf::from(std::env::var("AAT_TEST_ROOT")?);
        let api = Client::new()?;
        let mut failed = 0;
        for id in std::env::var("AAT_TEST_IDS")?.split(',') {
            let tool = TOOLS.iter().find(|a| a.id == id).unwrap();
            match api.update(&root, tool) {
                Ok(msg) => println!("{id} {msg}"),
                Err(e) => {
                    println!("{id}: {e}");
                    failed += 1
                }
            }
        }
        assert_eq!(failed, 0);
        Ok(())
    }
}

#[cfg(test)]
mod smoke {
    use crate::{
        catalog::TOOLS,
        run::{Job, Stop},
        update::Install,
        *,
    };
    #[test]
    #[ignore = "runs previously installed programs on synthetic local data"]
    fn local_programs() -> R<()> {
        let root = std::path::PathBuf::from(std::env::var("AAT_TEST_ROOT")?);
        let dir = root.join("Synthetic samples");
        std::fs::create_dir_all(&dir)?;
        std::fs::write(
            dir.join("sample.txt"),
            b"FORENSIC_SAMPLE \nOne harmless phrase\n",
        )?;
        std::fs::write(
            dir.join("demo.yar"),
            "rule demonstration { strings: $a=\"FORENSIC_SAMPLE\" condition: $a }",
        )?;
        std::fs::write(dir.join("sample.pkl"), b"\x80\x04N.")?;
        std::fs::write(
            dir.join("data.jsonl"),
            "{\"event_id\":\"1\",\"kind\":\"model_call\",\"timestamp\":\"2026-01-01T00:00:00Z\",\"description\":\"demo\"}\n",
        )?;
        let mut disk = vec![0u8; 1048576];
        disk[510] = 85;
        disk[511] = 170;
        disk[450] = 7;
        disk[454] = 1;
        disk[458] = 254;
        disk[459] = 7;
        std::fs::write(dir.join("table.img"), disk)?;
        std::fs::copy(std::env::current_exe()?, dir.join("sample.exe"))?;
        let mut z = zip::ZipWriter::new(std::fs::File::create(dir.join("demo.zip"))?);
        z.start_file(
            "conversations.json",
            zip::write::SimpleFileOptions::default(),
        )?;
        std::io::Write::write_all(&mut z,br#"[{"id":"abc","title":"Synthetic conversation","current_node":"a","mapping":{"a":{"id":"a","message":{"id":"aa","create_time":1700000000,"author":{"role":"user"},"content":{"content_type":"text","parts":["test phrase"]}}}}}]"#)?;
        z.finish()?;
        let mut errors = 0;
        for (id, mode, sample) in [
            ("yara", 0, "sample.txt"),
            ("agentdfir", 0, "demo.zip"),
            ("rea", 1, "sample.txt"),
            ("picklescan", 0, "sample.pkl"),
            ("agenttrace", 0, "data.jsonl"),
            ("tsk", 0, "table.img"),
            ("floss", 0, "sample.exe"),
            ("trace", 2, "trace"),
            ("hindsight", 0, "chrome"),
            ("hayabusa", 0, "events"),
            ("chainsaw", 0, "events"),
            ("fickling", 0, "sample.pkl"),
            ("modelaudit", 0, "sample.pkl"),
        ] {
            let tool = TOOLS.iter().find(|t| t.id == id).unwrap();
            if !dir.join(sample).exists() {
                continue;
            }
            let Some(install) = Install::get(&root, tool) else {
                continue;
            };
            let result = Job {
                root: root.clone(),
                tool,
                mode,
                install: Some(install),
                input: dir.join(sample).display().to_string(),
                case: "Synthetic".into(),
                rule: dir.join("demo.yar").display().to_string(),
            }
            .run(Stop::default())?;
            println!(
                "{id} {}: {}",
                result.ok,
                result.text.chars().take(300).collect::<String>()
            );
            if !result.ok
                || (id == "yara" && !result.text.contains("demonstration"))
                || (id == "rea" && !result.text.contains("FORENSIC_SAMPLE"))
            {
                errors += 1;
            }
        }
        assert_eq!(errors, 0);
        Ok(())
    }
}
#[cfg(test)]
mod vm;
