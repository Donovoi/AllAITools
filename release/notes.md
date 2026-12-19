**Download AllAITools-Windows-x64.zip** for the full portable kit. Extract the whole folder to a short, writable location such as `D:\DFIR` and run `AllAITools.exe`. No SDK, compiler, system Python or system Node installation is needed. The separate EXE is the launcher only.

- 29 entries work from the extracted folder, including two built-in Rust tools.
- Use **Link local** for Autopsy, FTK Imager, KAPE, Wireshark and X-Ways Forensics. These five applications are supplied separately by their vendors.
- Automatic release checks are opt-in. The launcher asks before starting an external program. To enforce offline use, isolate the machine from the network.
- The bundled Rclone Triage is a nightly test build. Review provider support before acquisition.
- Check `SHA256SUMS` before use. The ZIP includes a program inventory, upstream notices and source archives.

**Test scope**

`VM-TESTS.json` records a check for each of the 34 entries. Tests include synthetic inputs, CLI option checks, window launches and behavior when an external product is missing. [Separate Windows VM tests](https://github.com/Donovoi/AllAITools/actions/runs/50457575353) opened FTK Imager, Autopsy and Wireshark. The KAPE and X-Ways executables were unavailable. Their checks cover the missing-program message and a substitute program that records the launch arguments. These checks do not establish forensic accuracy, live provider support or evidence admissibility.
