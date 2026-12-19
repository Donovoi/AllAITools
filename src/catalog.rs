#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Builtin,
    Github(&'static str), // Exact name or suffix, with {v} for a release version
    Python(&'static str),
    Rea,
    Local,
}
use Source::*;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Input {
    None,
    File,
    Folder,
    Either,
    Rule,
}
use Input::{Either, File, Folder, Rule};
pub type Mode = (&'static str, Input, &'static [&'static str]);
pub struct Tool {
    pub id: &'static str,
    pub group: &'static str,
    pub name: &'static str,
    pub detail: &'static str,
    pub repo: &'static str,
    pub source: Source,
    pub exe: &'static str,
    pub modes: &'static [Mode],
}
pub const GROUPS: &[&str] = &[
    "AI & agents",
    "Cloud & triage",
    "Models & safety",
    "Web & mobile",
    "Disk & memory",
    "Events & logs",
    "Reverse engineering",
    "Media & files",
];
macro_rules! tool {
    ($id:literal,$g:literal,$name:literal,$desc:literal,$repo:literal,$src:expr,$exe:literal,$($mode:expr),+ $(,)?)=>{
        Tool{id:$id,group:GROUPS[$g],name:$name,detail:$desc,repo:$repo,source:$src,exe:$exe,modes:&[$($mode),+]}
    }
}
// Argument templates are expanded individually. No shell interpretation or user-supplied flags.
pub static TOOLS: &[Tool] = &[
    tool!(
        "chats",
        0,
        "Chat explorer",
        "Read a ChatGPT JSON export and save a text report with all message branches, plus a Timesketch timeline for dated messages.",
        "",
        Builtin,
        "",
        ("Parse conversation export", File, &[])
    ),
    tool!(
        "agentdfir",
        0,
        "AgentDFIR",
        "Seal AI account exports or copied agent files into a case package, then analyze a working copy. Supports ChatGPT, Claude, Codex and Gemini.",
        "efij/AgentDFIR",
        Github("agentdfir-v{v}-windows-amd64.exe"),
        "agentdfir.exe",
        (
            "Collect account export",
            File,
            &[
                "collect",
                "--ai-export",
                "{in}",
                "--out",
                "{out}/case.adfir"
            ]
        ),
        (
            "Collect copied profile",
            Folder,
            &["collect", "--path", "{in}", "--out", "{out}/case.adfir"]
        ),
        (
            "Collect disk image",
            File,
            &["collect", "--image", "{in}", "--out", "{out}/case.adfir"]
        ),
        ("Analyze .adfir package", Either, &["analyze", "{in}"])
    ),
    tool!(
        "trace",
        0,
        "TRACE",
        "Find local AI applications, collect live artifacts or reconstruct a TRACE evidence folder. Collections may contain secrets.",
        "ionsec/trace",
        Github("trace-windows-amd64.exe"),
        "trace.exe",
        ("Discover on this computer", Input::None, &["discover"]),
        (
            "Collect from this computer",
            Input::None,
            &["collect", "--output", "{out}/evidence"]
        ),
        (
            "Analyze TRACE evidence",
            Folder,
            &["analyze", "{in}", "--risk-score"]
        ),
        (
            "Generate reports",
            Folder,
            &["report", "{in}", "--format", "all"]
        )
    ),
    tool!(
        "doubleagent",
        0,
        "DoubleAgent",
        "Collect agent files from a mounted image or build a timeline from an agent archive. The full portable kit includes a Windows build.",
        "seanthegeek/doubleagent",
        Github("doubleagent-windows-amd64.exe"),
        "doubleagent.exe",
        (
            "Collect mounted image",
            Folder,
            &["collect", "-r", "{in}", "-o", "{out}"]
        ),
        (
            "Build archive timeline",
            File,
            &["timeline", "{in}", "{out}/timeline"]
        )
    ),
    tool!(
        "agenttrace",
        0,
        "AgentTrace",
        "Reconstruct an incident from recorded agent telemetry in JSON or JSONL. The published Python package is called agentdfir.",
        "piyush295/agenttrace",
        Python("agentdfir"),
        "agenttrace.exe",
        (
            "Generate incident report",
            File,
            &[
                "report",
                "{in}",
                "--json-out",
                "{out}/report.json",
                "--md-out",
                "{out}/report.md"
            ]
        )
    ),
    tool!(
        "heap",
        0,
        "ChatGPT V8 Heap",
        "Recover conversation artifacts from a V8 .heapsnapshot. Reports stay inside the current run folder.",
        "jihunjoun/ChatGPT-V8-Heap-Forensics",
        Local,
        "heap_forensics.py",
        ("Parse heap snapshot", File, &["{in}", "{out}"])
    ),
    tool!(
        "rclone",
        1,
        "Rclone Triage",
        "Open Donovoi’s guided acquisition menu in a separate console. Select the source there. The transfer records and collected files stay together in this run folder. Nightly test builds.",
        "Donovoi/triage-with-rclone",
        Github("rclone-triage-windows-x64.zip"),
        "rclone-triage.exe",
        (
            "Interactive acquisition",
            Input::None,
            &["--tui", "--name", "{case}", "--output-dir", "{out}"]
        )
    ),
    tool!(
        "velo",
        1,
        "Velociraptor",
        "Inspect file metadata or inventory available forensic artifacts locally with the portable CLI.",
        "Velocidex/velociraptor",
        Github("velociraptor-v{v}-windows-amd64.exe.gz"),
        "velociraptor.exe",
        (
            "List built-in artifacts",
            Input::None,
            &["artifacts", "list"]
        ),
        ("Inspect file", File, &["fs", "stat", "{in}"])
    ),
    tool!(
        "kape",
        1,
        "KAPE",
        "Launch your local KAPE interface. Set the collection destination to the run folder in the external application.",
        "",
        Local,
        "gkape.exe",
        ("Open KAPE interface", Input::None, &[])
    ),
    tool!(
        "llm",
        1,
        "LLM-DFIR",
        "Run the local Python triage script to collect AI artifacts on this computer. The full kit includes Python.",
        "SiteQ8/LLM-DFIR",
        Local,
        "llm_triage.py",
        (
            "Collect local artifacts",
            Input::None,
            &["--output", "{out}/evidence"]
        )
    ),
    tool!(
        "modelaudit",
        2,
        "ModelAudit",
        "Statically scan a local model or model directory for suspicious structures. Treat detections as leads.",
        "promptfoo/modelaudit",
        Python("modelaudit"),
        "modelaudit.exe",
        (
            "Scan local model",
            Either,
            &["scan", "{in}", "--format", "json"]
        )
    ),
    tool!(
        "picklescan",
        2,
        "PickleScan",
        "Scan a model file or directory for potentially dangerous pickle operations.",
        "mmaitre314/picklescan",
        Python("picklescan"),
        "picklescan.exe",
        ("Scan local path", Either, &["-p", "{in}"])
    ),
    tool!(
        "fickling",
        2,
        "Fickling",
        "Check a Python pickle file with Trail of Bits’ static analyzer.",
        "trailofbits/fickling",
        Python("fickling"),
        "fickling.exe",
        ("Check pickle safety", File, &["--check-safety", "{in}"])
    ),
    tool!(
        "hindsight",
        3,
        "Hindsight",
        "Build a browser timeline from an acquired profile folder. The report can contain sensitive browsing data.",
        "RyanDFIR/hindsight",
        Github("hindsight.exe"),
        "hindsight.exe",
        (
            "Export browser timeline",
            Folder,
            &["-i", "{in}", "-o", "{out}/history", "-f", "sqlite"]
        )
    ),
    tool!(
        "mister",
        3,
        "Mister Skinnylegs",
        "Inspect web app artifacts in a copied profile. The full kit includes the browser readers.",
        "cclgroupltd/mister-skinnylegs",
        Local,
        "mister-skinnylegs.py",
        (
            "Chromium profile",
            Folder,
            &["chromium", "-p", "{in}", "-o", "{out}/reports"]
        ),
        (
            "Firefox profile with cache2 subfolder",
            Folder,
            &[
                "mozilla",
                "-p",
                "{in}",
                "-c",
                "{in}/cache2",
                "-o",
                "{out}/reports"
            ]
        )
    ),
    tool!(
        "aleapp",
        3,
        "ALEAPP",
        "Parse Android application artifacts and logs from a forensic extraction.",
        "abrignoni/ALEAPP",
        Github("ALEAPP-{v}-windows-x64-portable.zip"),
        "aleapp.exe",
        (
            "Android ZIP extraction",
            File,
            &["-t", "zip", "-i", "{in}", "-o", "{out}/reports"]
        ),
        (
            "Extracted directory",
            Folder,
            &["-t", "fs", "-i", "{in}", "-o", "{out}/reports"]
        )
    ),
    tool!(
        "ileapp",
        3,
        "iLEAPP",
        "Parse iOS application artifacts and device logs from a forensic extraction.",
        "abrignoni/iLEAPP",
        Github("iLEAPP-{v}-windows-x64-portable.zip"),
        "ileapp.exe",
        (
            "iOS ZIP extraction",
            File,
            &["-t", "zip", "-i", "{in}", "-o", "{out}/reports"]
        ),
        (
            "Extracted directory",
            Folder,
            &["-t", "fs", "-i", "{in}", "-o", "{out}/reports"]
        )
    ),
    tool!(
        "tsk",
        4,
        "The Sleuth Kit",
        "Read the partition layout and sector offsets from a disk image using mmls.",
        "sleuthkit/sleuthkit",
        Github("sleuthkit-{v}-win32.zip"),
        "mmls.exe",
        ("List partitions", File, &["{in}"])
    ),
    tool!(
        "vol",
        4,
        "Volatility 3",
        "Inspect an acquired Windows memory image. Symbol resolution can contact Microsoft or other symbol servers.",
        "volatilityfoundation/volatility3",
        Github("volatility3-win-exes-{v}.zip"),
        "vol.exe",
        ("System information", File, &["-f", "{in}", "windows.info"]),
        ("Process list", File, &["-f", "{in}", "windows.pslist"]),
        ("Process tree", File, &["-f", "{in}", "windows.pstree"])
    ),
    tool!(
        "sqlite",
        4,
        "DB Browser for SQLite",
        "Open a working copy of a database in read-only mode. Include matching WAL files in your working copy. Export results in the external window.",
        "sqlitebrowser/sqlitebrowser",
        Github("DB.Browser.for.SQLite-v{v}-win64.zip"),
        "DB Browser for SQLite.exe",
        ("Open read-only", File, &["-R", "{in}"])
    ),
    tool!(
        "autopsy",
        4,
        "Autopsy",
        "Open Autopsy with its bundled Java runtime. Use the run folder as the case destination in the new case wizard.",
        "sleuthkit/autopsy",
        Local,
        "autopsy64.exe",
        ("Open case manager", Input::None, &[])
    ),
    tool!(
        "ftk",
        4,
        "FTK Imager",
        "Download the signed Exterro setup or link your existing FTK Imager. Choose the case destination inside FTK Imager.",
        "",
        Local,
        "FTK Imager.exe",
        ("Open imager", Input::None, &[])
    ),
    tool!(
        "xways",
        4,
        "X-Ways Forensics",
        "Launch your licensed local installation. Choose a working copy and save exports into the run folder.",
        "",
        Local,
        "xwforensics64.exe",
        ("Open application", Input::None, &[])
    ),
    tool!(
        "hayabusa",
        5,
        "Hayabusa",
        "Create a CSV timeline of Windows event logs in a copied EVTX directory.",
        "Yamato-Security/hayabusa",
        Github("hayabusa-{v}-win-x64.zip"),
        "hayabusa-{v}-win-x64.exe",
        (
            "Event timeline",
            Folder,
            &[
                "dfir-timeline",
                "-d",
                "{in}",
                "-o",
                "{out}/events.csv",
                "-q",
                "-w"
            ]
        )
    ),
    tool!(
        "chainsaw",
        5,
        "Chainsaw",
        "Convert Windows EVTX records into a text dump for review and correlation.",
        "WithSecureOpenSource/chainsaw",
        Github("chainsaw_x86_64-pc-windows-msvc.zip"),
        "chainsaw.exe",
        ("Dump event records", Either, &["dump", "{in}"])
    ),
    tool!(
        "wireshark",
        5,
        "Wireshark",
        "Review a saved capture with name resolution disabled. Live capture drivers are separate. Extensions may generate network traffic.",
        "",
        Local,
        "Wireshark.exe",
        (
            "Open PCAP with name resolution disabled",
            File,
            &["-n", "-r", "{in}"]
        )
    ),
    tool!(
        "timeline",
        5,
        "Timeline Explorer",
        "Open your installed Timeline Explorer to review CSV timelines. Use the case folder to locate a previous export.",
        "",
        Local,
        "TimelineExplorer.exe",
        ("Open timeline viewer", Input::None, &[])
    ),
    tool!(
        "evtxecmd",
        5,
        "EvtxECmd",
        "Use Eric Zimmerman’s installed event log parser to build CSV reports.",
        "EricZimmerman/evtx",
        Local,
        "EvtxECmd.exe",
        (
            "Export EVTX folder",
            Folder,
            &["-d", "{in}", "--csv", "{out}"]
        )
    ),
    tool!(
        "rea",
        6,
        "REA",
        "Inspect local files and saved captures with Reverse Engineer Anything. Export the MCP configuration for a trusted client. No account setup is required.",
        "morluto/rea",
        Rea,
        "rea.mjs",
        (
            "Inspect application or binary",
            File,
            &["inspect-artifact", "{in}", "--format", "json"]
        ),
        (
            "List file strings",
            File,
            &["inspect-file-strings", "{in}", "--format", "json"]
        ),
        (
            "Check available engines",
            Input::None,
            &["doctor", "--json"]
        ),
        (
            "Inspect saved packet capture",
            File,
            &["inspect-pcap-capture", "{in}", "--format", "json"]
        )
    ),
    tool!(
        "floss",
        6,
        "FLOSS",
        "Extract static strings from an executable for forensic review.",
        "mandiant/flare-floss",
        Github("floss-v{v}-windows.zip"),
        "floss.exe",
        (
            "Extract static strings",
            File,
            &["--language", "none", "--only", "static", "--", "{in}"]
        )
    ),
    tool!(
        "yara",
        6,
        "YARA",
        "Check one file against a local, trusted YARA rule set.",
        "VirusTotal/yara",
        Github("*-win64.zip"),
        "yara64.exe",
        ("Match rule file", Rule, &["{rule}", "{in}"])
    ),
    tool!(
        "hash",
        7,
        "SHA-256",
        "Calculate a SHA-256 digest for a file without opening it in its associated application. Save the digest with the file size and path.",
        "",
        Builtin,
        "",
        ("Hash one file", File, &[])
    ),
    tool!(
        "c2pa",
        7,
        "C2PA Tool",
        "Check embedded content credentials. Remote manifests and trust information may be resolved online.",
        "contentauth/c2patool",
        Github("v{v}-x86_64-pc-windows-msvc.zip"),
        "c2patool.exe",
        ("Inspect provenance", File, &["{in}", "--info"])
    ),
    tool!(
        "exif",
        7,
        "ExifTool",
        "Read image, document and media metadata. Extracts embedded tags from a local file.",
        "exiftool/exiftool",
        Local,
        "exiftool.exe",
        ("Extract metadata", File, &["-a", "-G1", "-s", "{in}"])
    ),
];
pub static UV: Tool = tool!(
    "uv",
    2,
    "uv",
    "Private Python package manager",
    "astral-sh/uv",
    Github("uv-x86_64-pc-windows-msvc.zip"),
    "uv.exe",
    ("Version", Input::None, &["--version"])
);
impl Tool {
    pub fn managed(&self) -> bool {
        !matches!(self.source, Local | Builtin)
    }
    pub fn net_note(&self) -> &'static str {
        match self.id {
            "rclone" => {
                "Rclone can contact your selected provider, authenticate an account and transfer files. Its case folder can contain credentials."
            }
            "vol" => {
                "Volatility can request debugging symbols from Microsoft or other configured servers."
            }
            "c2pa" => {
                "This tool may fetch an external manifest or check trust information, revealing the requested URL."
            }
            "rea" => {
                "REA may query package services or configured analysis engines. This launch does not configure an AI account."
            }
            _ => {
                "This third-party program may contact online services. The launcher does not enforce network isolation."
            }
        }
    }
}
