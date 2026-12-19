# AllAITools

AllAITools is a Windows x64 workbench for digital forensics and incident response. The Rust application runs two offline analyses itself and launches other tools as separate processes. It works without a background service or administrator access. Individual applications may need additional permissions.

## Start a case

1. Put `AllAITools.exe` in an empty, writable folder on a trusted local drive. Use a short path such as `C:\DFIR\AllAITools` when possible. Keep it separate from the evidence.
2. Enter your case ID. Choose a category and a tool in the sidebar, or search by name.
3. For a first offline run, select **AI & agents → Chat explorer** and drop in a copy of a ChatGPT `conversations.json` file. For any file, choose **Media & files → SHA-256**.
4. For an external program, select **Install latest** or **Link local**. Check the program and source before approving. Linked installations remain under your control. Use a working copy of the input.
5. Choose the action and select **Run tool**. Review the network notice. External applications may contact their own services, open other windows, write to their inputs, or need separate licenses.
6. Review the preview and open the result folder. A nonzero exit code may indicate a finding, a partial result or an error. Check the original report.

The app keeps these folders beside the executable.

| Location | Contents |
| --- | --- |
| `Tools/<id>/active.json` | Program path, version, source identity and SHA-256 of the entry point |
| `Tools/<id>/<release>-<time>/` | Managed installation. Previous versions stay available. |
| `Cases/<case>/<UTC time>-<tool>/` | Run record, captured standard output and errors where available, and tool-specific files |
| `settings.json` | Automatic update preference and last check time |

Protect the entire workspace. Reports, command arguments, chat content, transferred files and account settings can contain confidential data. Use an encrypted destination with appropriate access controls. Do not commit case material. The launcher does not upload evidence. Windows may retrieve cloud-backed files when opened. An isolated host is required to enforce a network boundary.

## Tool coverage

| Category | Tools and usage |
| --- | --- |
| AI & agents | Chat explorer reads an array of conversation trees up to 128 MiB. It preserves alternate branches in text and writes dated messages to `timesketch.jsonl` for manual [Timesketch import](https://github.com/google/timesketch/blob/master/docs/guides/user/import-from-json-csv.md). AgentDFIR collects or analyzes packages. TRACE discovers, collects and processes evidence. DoubleAgent processes mounted images and archives. AgentTrace reads a telemetry file. ChatGPT V8 Heap reads a JavaScript snapshot. |
| Cloud & triage | [Rclone Triage](https://github.com/Donovoi/triage-with-rclone) launches its own console with the case name and run directory. Select the provider and items there. Use the tool's own exit command to close cleanly. It follows the upstream nightly channel, which comprises test builds. Also includes Velociraptor, KAPE and LLM-DFIR. |
| Models & safety | ModelAudit, PickleScan and Fickling for static checks. Never load an untrusted model to try it. |
| Web & mobile | Hindsight and Mister Skinnylegs for copied profiles. ALEAPP and iLEAPP for existing extractions. |
| Disk & memory | The Sleuth Kit's mmls, Volatility 3, DB Browser for SQLite and local links for X-Ways, Autopsy and FTK Imager. Export manually from interactive GUIs. |
| Events & logs | Hayabusa, Chainsaw, EvtxECmd, Timeline Explorer and Wireshark. |
| Reverse engineering | [Reverse Engineer Anything](https://github.com/morluto/rea) for artifact inspection, printable strings and diagnostics. This does not configure AI accounts, install disassemblers, or register MCP services. FLOSS and YARA support local static analysis. |
| Media & files | Built-in SHA-256, C2PA Tool and ExifTool. |

Use **Link local** for KAPE, X-Ways, Autopsy, FTK Imager, Wireshark, Timeline Explorer, ExifTool, EvtxECmd and the Python scripts for LLM-DFIR, Mister Skinnylegs and ChatGPT V8 Heap. The scripts need a configured `python.exe` on PATH. Use `exiftool.exe` without the `(-k)` pause option. DoubleAgent also needs a local executable until it publishes a compatible release. For a linked REA entry, choose `rea.mjs` and provide a compatible Node.js on PATH. The exact repositories, filenames and argument templates are in [the catalog](src/catalog.rs).

## Releases and trust

The first launch makes no update request. In **Updates & settings**, approve one check or turn on automatic updates. Automatic checks run when due after startup and every six hours while open. No scheduled task is installed. Only the launcher and managed installations participate. External tools still display a separate notice each time. No firewall rules are changed.

The updater queries public GitHub releases. Windows assets need a matching filename and a published SHA-256. An older SQLite release uses its published checksum from the release notes. Downloads are size limited. Archive extraction rejects unsafe paths and symbolic links. The updater keeps older installations and switches the active record only after validation. A failed check leaves the previous record in place. If a release or matching asset is missing, link a trusted local copy or retry later. GitHub applies request limits.

REA uses the matching `rea-agents` version from npm with lifecycle scripts disabled and a private checksum-pinned Node runtime. Managed Python tools use a private uv, Python and version-specific environments. Package managers resolve dependencies using their own trust mechanisms. Package installation may run code. Keep the workspace at its original path after installing Python tools. Repair moved environments by installing again in a fresh workspace. The launcher verifies each linked or managed entry point before running it. Hashes detect changes and do not establish publisher identity or verify every dependency.

For launcher updates, a newer stable `vMAJOR.MINOR.PATCH` release must contain `AllAITools.exe` with GitHub's SHA-256 digest. The verified replacement takes effect on next launch. The previous executable stays beside it as a `.previous` file. Before recovery close the app and verify the file you intend to restore. For a tool rollback use **Link local** on the retained executable.

## Development

Use current stable Rust on Windows x64 with MSVC Build Tools, or the Windows GNU LLVM target with LLVM-MinGW. The GUI uses egui and OpenGL. No additional webview or system-wide runtime is required for the launcher.

```powershell
cargo fmt --check
cargo test --locked --release
cargo build --locked --release
```

The default tests are offline. The ignored installer and integration tests are opt-in. Use an empty disposable workspace, set `AAT_TEST_ROOT` to its absolute local path and `AAT_TEST_IDS` to a comma-separated list of catalog IDs. The installer test contacts upstream servers and installs programs. The integration test launches installed tools on synthetic samples. Neither test is part of ordinary CI.

```powershell
cargo test --release checks::installs -- --ignored --nocapture
cargo test --release smoke::local_programs -- --ignored --nocapture
```

The Windows workflow builds every push to main. A version tag matching Cargo.toml publishes the launcher and checksum. Upstream software retains its own license. This repository contains launcher code and does not redistribute the external applications.

## Forensic limitations

The launcher records the action, timestamps, input path, arguments and available version and exit status. It does not certify a chain of custody or validate the findings. Preserve original media and associated files, including SQLite journals. TRACE analysis and AgentDFIR package analysis use a new working copy. Other programs may change their input area. The stop button can leave partial files or child processes. Use the native exit command during acquisition. Validate each program version and action against known data before casework.
