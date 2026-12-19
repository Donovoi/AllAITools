**[Download the full Windows x64 kit](https://github.com/Donovoi/AllAITools/releases/download/v0.3.0/AllAITools-Windows-x64.7z)**

Verify the checksum, extract the entire 7z archive to a short writable local path such as `D:\DFIR`, then start `AllAITools.exe`. Allow 4 GiB for the extracted files plus room for cases. The separate EXE is the launcher only. Use a fresh folder for this release so you get the new applications and keep old cases intact.

### Included in the kit

- 31 entries are ready after extraction. Autopsy includes Java. Wireshark, TShark and Capinfos support saved captures. Live capture drivers are excluded.
- REA includes Node.js, its MCP server and Windows native module. **Export MCP config** saves `MCP\rea.json` for a trusted client. The profile enables artifact inspection and saved packet captures. Re-export it after moving or updating. Clients can access files and send data to a model outside the launcher's prompts.
- No compiler or system Python, Node.js, Java or .NET SDK installation is needed. Release checks are opt-in. Rclone Triage follows upstream nightly test builds.

### Vendor applications

- FTK Imager’s **Download & install** button retrieves the pinned Exterro package after confirmation, checks its digest and publisher, then opens the Windows wizard. Use **Link local** if the application is installed elsewhere.
- For KAPE or X-Ways, select **Official download** and complete the vendor's registration or license checks. Use **Install ZIP** for a verified standard archive or **Link local** for an existing copy.

### Validation

See `VM-TESTS.json` for all 34 checks. The Windows VMs tested the relocated kit with synthetic data, application windows, CLI options and MCP requests. A separate VM tested the FTK download, signature and extracted application window. The interactive wizard and licensed KAPE and X-Ways applications were outside the tests. Their ZIP import and local launch paths were checked with test files. Validate against known evidence before casework.
