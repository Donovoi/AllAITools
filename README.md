# AllAITools

AllAITools is a Windows x64 workbench for digital forensics and incident response. The Rust application runs two offline analyses itself and launches other tools as separate processes. It works without a background service or administrator access. Individual applications may need additional permissions.

**[Download the full Windows x64 kit](https://github.com/Donovoi/AllAITools/releases/latest/download/AllAITools-Windows-x64.7z)** · [Checksums and VM results](https://github.com/Donovoi/AllAITools/releases/latest)

Use a 7z-compatible extractor such as [7-Zip](https://www.7-zip.org/) and allow 4 GiB for the extracted files, plus space for cases.

The full kit contains 31 ready-to-run entries, including two built-in analyses. It includes prebuilt programs and private runtimes for Python, Java, Node.js and .NET Desktop. No compiler or SDK is needed. The standalone EXE is for launcher-only installations and updates. Existing users should extract the new kit to a fresh folder to get the new programs.

## Start a case

1. Use PowerShell's `Get-FileHash` to compare the download with the published `SHA256SUMS`. Extract the full kit to an empty, writable folder on a trusted local drive, such as `D:\DFIR`. Keep it separate from the evidence. Run `AllAITools.exe` from that folder.
2. Enter your case ID. Choose a category and a tool in the sidebar, or search by name.
3. For a first offline run, select **AI & agents → Chat explorer** and drop in a copy of a ChatGPT `conversations.json` file. For any file, choose **Media & files → SHA-256**.
4. Use a working copy of the input. Autopsy and Wireshark are included. For FTK Imager, KAPE and X-Ways Forensics, use the installation options below or **Link local**.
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

## Vendor software

| Tool | How to use it |
| --- | --- |
| Autopsy | Launch the bundled program. Its own Java runtime travels with the kit. Choose the run folder for new case files. |
| Wireshark | Select an existing capture. The launcher disables name resolution for this action. [Npcap](https://www.wireshark.org/docs/wsdg_html_chunked/ChLibsPcap) and USB capture drivers are excluded. |
| [FTK Imager](https://www.exterro.com/digital-forensics-software/ftk-imager) | **Download & install** requests permission, retrieves the Exterro 8.3.1.6 archive, verifies its SHA-256 and checks the Windows publisher signature. Finish the vendor wizard. Windows may request elevation. The launcher recognizes the tested executable at standard paths. Use **Link local** for another location. |
| [KAPE](https://www.kroll.com/en/services/cyber/reactive-services/kroll-artifact-parser-and-extractor-kape) and [X-Ways](https://www.x-ways.net/winhex/license.html) | **Official download** opens the vendor's request or license page after confirmation. Obtain your authorized copy. Choose **Install ZIP** for a standard ZIP containing `gkape.exe` or `xwforensics64.exe`. For encrypted or other packages follow the vendor instructions and use **Link local**. |

Verify local vendor packages before importing. ZIP installation records hashes and selects the executable without running it. Imported and linked programs stay under your control.

## REA and MCP

Choose **Reverse engineering → REA → Export MCP config**. The preview shows the generated JSON. **Open result folder** opens the `MCP` directory containing `rea.json`. Copy the `rea` entry into the `mcpServers` map of a trusted stdio client. Preserve the client's other settings. Re-export after moving the kit, changing the Wireshark link or updating REA.

The provided profile uses REA's artifact and packet capture families. It includes the private Node.js runtime, REA server and npm dependencies, Windows native module, TShark and Capinfos. The configuration uses absolute paths. It needs no package runner or live capture driver. Optional debuggers, commercial engines, unrelated REA providers, model accounts and the MCP client itself are separate.

Export is offline. A client can run tools and read files outside the launcher's prompts, and its model may receive results over the internet. Review permissions and network controls before importing. AllAITools never changes a client's settings.

## Tool coverage

| Category | Tools and usage |
| --- | --- |
| AI & agents | Chat explorer reads an array of conversation trees up to 128 MiB. It preserves alternate branches in text and writes dated messages to `timesketch.jsonl` for manual [Timesketch import](https://github.com/google/timesketch/blob/master/docs/guides/user/import-from-json-csv.md). AgentDFIR collects or analyzes packages. TRACE discovers, collects and processes evidence. DoubleAgent processes mounted images and archives. AgentTrace reads a telemetry file. ChatGPT V8 Heap reads a JavaScript snapshot. |
| Cloud & triage | [Rclone Triage](https://github.com/Donovoi/triage-with-rclone) launches its own console with the case name and run directory. Select the provider and items there. Use the tool's own exit command to close cleanly. It follows the upstream nightly channel, which comprises test builds. Also includes Velociraptor, KAPE and LLM-DFIR. |
| Models & safety | ModelAudit, PickleScan and Fickling for static checks. Never load an untrusted model to try it. |
| Web & mobile | Hindsight and Mister Skinnylegs for copied profiles. Include a cache2 subfolder in a Firefox working copy. ALEAPP and iLEAPP for existing extractions. |
| Disk & memory | The Sleuth Kit's mmls, Volatility 3, DB Browser for SQLite, Autopsy, X-Ways and FTK Imager. Export manually from interactive GUIs. |
| Events & logs | Hayabusa, Chainsaw, EvtxECmd, Timeline Explorer and Wireshark. |
| Reverse engineering | [Reverse Engineer Anything](https://github.com/morluto/rea) for artifact inspection, printable strings and diagnostics. This does not configure AI accounts, install disassemblers, or register MCP services. FLOSS and YARA support local static analysis. |
| Media & files | Built-in SHA-256, C2PA Tool and ExifTool. |

The kit's `TOOLS.json` lists each bundled entry point, version and SHA-256. See [the catalog](src/catalog.rs) for launch arguments, filenames and repositories. Optional replacement scripts selected through **Link local** require their own Python or Node environment on PATH.

## VM test scope

The release includes `VM-TESTS.json` for all 34 entries. Each candidate is extracted into a different folder in a fresh Windows VM. Tests cover startup, bundled paths and hashes, synthetic results, CLI arguments, GUI windows and a local MCP client. A separate VM uses the actual FTK download and verification code, extracts the application for testing and opens its window. The interactive installation wizard is left to the operator. KAPE and X-Ways checks cover local ZIP import, missing software and launch arguments using test programs. Their licensed binaries were unavailable. Live cloud acquisition, real memory analysis and individual plugins require separate validation.

## Releases and trust

The first launch makes no update request. In **Updates & settings**, approve one check or turn on automatic updates. Automatic checks run when due after startup and every six hours while open. No scheduled task is installed. Only the launcher and managed installations participate. External tools still display a separate notice each time. No firewall rules are changed.

The updater queries public GitHub releases. Windows assets need a matching filename and a published SHA-256. An older SQLite release uses its published checksum from the release notes. Downloads are size limited. Archive extraction rejects unsafe paths and symbolic links. The updater keeps older installations and switches the active record only after validation. A failed check leaves the previous record in place. If a release or matching asset is missing, link a trusted local copy or retry later. GitHub applies request limits.

REA uses the matching `rea-agents` version from npm with lifecycle scripts disabled and a private checksum-pinned Node runtime. Bundled scripts share an embedded Python runtime. Later Python updates use a private uv and isolated environments with source builds disabled. These updated environments may need reinstallation after moving. Package managers use their own trust mechanisms. The launcher verifies each linked or bundled entry point before running it. Hashes detect changes and do not establish publisher identity or verify every dependency.

The bundle includes fixed versions of Autopsy, Wireshark, LLM-DFIR, ChatGPT V8 Heap, Mister Skinnylegs, Timeline Explorer, EvtxECmd and ExifTool. Refresh these and the private runtime files from a new full kit. Extract into a new folder and keep the old workspace with its cases. DoubleAgent was compiled from the pinned upstream commit and can switch to a compatible upstream binary when published.

For launcher updates, a newer stable `vMAJOR.MINOR.PATCH` release must contain `AllAITools.exe` with GitHub's SHA-256 digest. The verified replacement takes effect on next launch. The previous executable stays beside it as a `.previous` file. Before recovery close the app and verify the file you intend to restore. For a tool rollback use **Link local** on the retained executable.

## Development

Use current stable Rust on Windows x64 with MSVC Build Tools, or the Windows GNU LLVM target with LLVM-MinGW. The GUI uses egui and Direct3D 12. No additional webview or system-wide runtime is required for the launcher.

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

For maintainers, run **Windows tool packs** and update [the component run IDs](release/packs.json) on `portable-vm`. Wait for **Prepare portable runtime and application files** to finish. Pin that successful run in [data-run.txt](release/data-run.txt) before artifacts expire. Push the pin and release changes to `portable-vm` to compile, assemble, relocate and test the candidate. Fast-forward main to the verified commit and tag it with the Cargo version prefixed by `v`. The publisher verifies the matching VM run, archive and checksums, then publishes those exact bytes. Component versions and packaging steps are under [release](release/). See the upstream notices and source archives for license details.

## Forensic limitations

The launcher records the action, timestamps, input path, arguments and available version and exit status. It does not certify a chain of custody or validate the findings. Preserve original media and associated files, including SQLite journals. TRACE analysis and AgentDFIR package analysis use a new working copy. Other programs may change their input area. The stop button can leave partial files or child processes. Use the native exit command during acquisition. Validate each program version and action against known data before casework.
