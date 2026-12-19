//! Derive a relocatable REA command from the same installation used by the GUI.
//! Exporting configuration never edits a client's settings or starts a server.
use crate::{R, catalog::TOOLS, hash, update::Install, write_json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

pub fn node(root: &Path) -> R<PathBuf> {
    let runtime = root.join("Tools/rea/runtime");
    let node = runtime.join("node-v24.24.0-win-x64/node.exe");
    if hash(&node)? != fs::read_to_string(runtime.join("verified.sha256"))?.trim() {
        return Err("Portable Node verification failed".into());
    }
    Ok(node)
}
pub fn capture_tools(root: &Path) -> R<BTreeMap<&'static str, PathBuf>> {
    let wire = TOOLS.iter().find(|t| t.id == "wireshark").unwrap();
    let installed = Install::get(root, wire)
        .ok_or("Wireshark is missing. Extract the complete kit or link Wireshark first.")?;
    let program = installed.path(root);
    if hash(&program)? != installed.hash {
        return Err("Wireshark changed. Verify and link it again.".into());
    }
    let dir = program.parent().ok_or("Invalid Wireshark location")?;
    let mut env = BTreeMap::new();
    for (key, name) in [
        ("REA_TSHARK_COMMAND", "tshark.exe"),
        ("REA_CAPINFOS_COMMAND", "capinfos.exe"),
    ] {
        let file = dir.join(name);
        if !file.is_file() {
            return Err(
                format!("Missing {name} beside Wireshark.exe. Extract the complete kit.").into(),
            );
        }
        env.insert(key, file);
    }
    Ok(env)
}
pub fn configuration(root: &Path, inst: &Install) -> R<serde_json::Value> {
    if !inst.managed {
        return Err("Use a managed REA installation for portable MCP configuration.".into());
    }
    let script = inst.path(root);
    if hash(&script)? != inst.hash {
        return Err("REA verification failed".into());
    }
    let native = script
        .parent()
        .and_then(Path::parent)
        .ok_or("Missing REA package")?
        .join("native/windows/build");
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(native.join("manifest.json"))?)?;
    if manifest["artifactSha256"].as_str()
        != Some(hash(&native.join("rea-windows-x64.node"))?.as_str())
    {
        return Err("REA Windows native module verification failed.".into());
    }
    let mut env = serde_json::to_value(capture_tools(root)?)?;
    env["REA_MCP_TOOL_FAMILIES"] = serde_json::json!("artifact,pcap");
    Ok(
        serde_json::json!({"mcpServers":{"rea":{"command":node(root)?,"args":[script,"mcp"],"env":env}}}),
    )
}
pub fn export(root: &Path, inst: &Install) -> R<(PathBuf, String)> {
    let config = configuration(root, inst)?;
    let folder = root.join("MCP");
    fs::create_dir_all(&folder)?;
    let file = folder.join("rea.json");
    write_json(&file, &config)?;
    Ok((folder, serde_json::to_string_pretty(&config)?))
}
