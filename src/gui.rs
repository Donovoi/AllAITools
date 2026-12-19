use crate::{
    catalog::*,
    run::{Job, Outcome, Stop},
    update::{Client, Install},
    *,
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{atomic::Ordering, mpsc::*},
    time::{Duration, Instant},
};

const NAV: Color32 = Color32::from_rgb(18, 32, 49);
const SUB: Color32 = Color32::from_rgb(29, 47, 68);
const FADE: Color32 = Color32::from_rgb(171, 192, 211);
const MINT: Color32 = Color32::from_rgb(93, 226, 194);
const TEAL: Color32 = Color32::from_rgb(0, 111, 98);
const INK: Color32 = Color32::from_rgb(19, 39, 57);
const GREY: Color32 = Color32::from_rgb(82, 104, 124);
const BG: Color32 = Color32::from_rgb(241, 245, 248);
const LINE: Color32 = Color32::from_rgb(213, 224, 232);
const WHITE: Color32 = Color32::WHITE;
const RED: Color32 = Color32::from_rgb(173, 58, 40);
const SIX_HOURS: i64 = 21600;

fn txt(s: impl Into<String>, size: f32, c: Color32) -> RichText {
    RichText::new(s).size(size).color(c)
}
fn bold(s: impl Into<String>, size: f32, c: Color32) -> RichText {
    txt(s, size, c).family(FontFamily::Name("semibold".into()))
}
fn button(ui: &mut Ui, label: &str, primary: bool) -> bool {
    let (bg, fg, bd) = if primary {
        (TEAL, WHITE, TEAL)
    } else {
        (WHITE, INK, LINE)
    };
    ui.add(
        Button::new(bold(format!("  {label}  "), 14., fg))
            .corner_radius(6)
            .fill(bg)
            .stroke(Stroke::new(1.0_f32, bd))
            .min_size(vec2(0., 34.)),
    )
    .clicked()
}
fn card() -> Frame {
    Frame::new()
        .fill(WHITE)
        .corner_radius(12)
        .inner_margin(20)
        .stroke(Stroke::new(1.0_f32, LINE))
}
fn logo(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(37., 40.), Sense::hover());
    let p = ui.painter();
    let c = r.center();
    for j in [1, 0, -1] {
        let d = c + vec2(0., j as f32 * 7.);
        let pts = [
            d + vec2(0., -9.),
            d + vec2(16., 0.),
            d + vec2(0., 9.),
            d + vec2(-16., 0.),
        ];
        p.add(Shape::convex_polygon(
            pts.to_vec(),
            if j == -1 { MINT } else { NAV },
            Stroke::new(2.0_f32, MINT),
        ));
    }
}
fn marker(ui: &mut Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(9., 12.), Sense::hover());
    ui.painter().circle_filled(r.center(), 3.5, color);
}
#[derive(Default, Deserialize, Serialize)]
struct Settings {
    auto: bool,
    last: i64,
}
enum Event {
    Folder(PathBuf),
    Progress(String),
    Finished(String, bool),
    Report(Outcome),
}
enum Prompt {
    Run(Box<Job>),
    Install(usize),
    Site(usize),
    Ftk(usize),
    Archive(usize, PathBuf),
    Mcp(Install),
    UpdateAll,
    Automatic,
    Link(usize),
    Stop,
}
pub struct App {
    root: PathBuf,
    settings: Settings,
    selected: usize,
    group: Option<usize>,
    filter: String,
    case: String,
    mode: usize,
    input: String,
    rule: String,
    updates: bool,
    installed: Vec<Option<Install>>,
    confirm: Option<Prompt>,
    busy: bool,
    doing: String,
    rx: Receiver<Event>,
    tx: Sender<Event>,
    stop: Option<Stop>,
    log: String,
    folder: Option<PathBuf>,
    failed: bool,
    start: Instant,
    #[cfg(feature = "preview")]
    frame: u32,
}
fn open(p: &Path) -> R<()> {
    fs::create_dir_all(p)?;
    hidden(r"C:\Windows\explorer.exe").arg(p).spawn()?;
    Ok(())
}
impl App {
    pub fn new(c: &eframe::CreationContext, root: PathBuf) -> Self {
        let ctx = &c.egui_ctx;
        let mut fonts = FontDefinitions::default();
        let mut faces = fonts.families[&FontFamily::Proportional].clone();
        if let Ok(bytes) = fs::read(r"C:\Windows\Fonts\segoeuib.ttf") {
            fonts
                .font_data
                .insert("bold".into(), FontData::from_owned(bytes).into());
            faces.insert(0, "bold".into());
        }
        fonts
            .families
            .insert(FontFamily::Name("semibold".into()), faces);
        if let Ok(bytes) = fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            fonts
                .font_data
                .insert("segoe".into(), FontData::from_owned(bytes).into());
            fonts
                .families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .insert(0, "segoe".into());
        }
        ctx.set_fonts(fonts);
        ctx.set_visuals(Visuals::light());
        ctx.style_mut(|s| {
            s.spacing.item_spacing = vec2(8., 8.);
            s.spacing.button_padding = vec2(9., 7.);
            s.spacing.interact_size.y = 28.;
            s.visuals.selection.bg_fill = Color32::from_rgb(173, 231, 223);
            s.visuals.selection.stroke.color = INK;
            s.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, TEAL);
            s.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, TEAL);
            s.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, LINE);
            s.visuals.extreme_bg_color = WHITE;
            s.text_styles
                .insert(TextStyle::Body, FontId::proportional(15.));
            s.text_styles
                .insert(TextStyle::Button, FontId::proportional(14.));
        });
        let (tx, rx) = channel();
        let settings = fs::read(root.join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let installed = TOOLS.iter().map(|t| Install::get(&root, t)).collect();
        Self {
            root,
            settings,
            selected: 0,
            group: Some(0),
            filter: String::new(),
            case: "Case-001".into(),
            mode: 0,
            input: String::new(),
            rule: String::new(),
            updates: false,
            installed,
            confirm: None,
            busy: false,
            doing: String::new(),
            rx,
            tx,
            stop: None,
            log: String::new(),
            folder: None,
            failed: false,
            start: Instant::now(),
            #[cfg(feature = "preview")]
            frame: 0,
        }
    }
    fn error(&mut self, s: impl ToString) {
        self.log = s.to_string();
        self.failed = true;
    }
    fn open(&mut self, path: PathBuf) {
        if let Err(e) = open(&path) {
            self.error(e)
        }
    }
    fn save(&mut self) {
        if let Err(e) = write_json(&self.root.join("settings.json"), &self.settings) {
            self.settings.auto = false;
            self.error(format!("Could not save preferences. {e}"))
        }
    }
    fn check(&mut self, only: Option<usize>) {
        if only.is_none() {
            self.settings.last = chrono::Utc::now().timestamp();
            self.save();
        }
        self.busy = true;
        self.failed = false;
        self.log.clear();
        self.doing = "Checking releases".into();
        self.folder = None;
        let tx = self.tx.clone();
        let root = self.root.clone();
        std::thread::spawn(move || {
            let mut summary = String::new();
            let mut failed = false;
            let api = match Client::new() {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(Event::Finished(e.to_string(), true));
                    return;
                }
            };
            if only.is_none() {
                let _ = tx.send(Event::Progress("Checking AllAITools".into()));
                match api.launcher(&root) {
                    Ok(s) => summary.push_str(&format!("AllAITools    {s}\n")),
                    Err(e) => {
                        summary.push_str(&format!("AllAITools    {e}\n"));
                        failed = true;
                    }
                }
            }
            for (i, t) in TOOLS.iter().enumerate() {
                if let Some(target) = only {
                    if i != target {
                        continue;
                    }
                } else if !t.managed() || !Install::get(&root, t).is_some_and(|x| x.managed) {
                    continue;
                }
                let _ = tx.send(Event::Progress(format!(
                    "Checking and installing {} if needed",
                    t.name
                )));
                match api.update(&root, t) {
                    Ok(s) => summary.push_str(&format!("{}    {s}\n", t.name)),
                    Err(e) => {
                        failed = true;
                        summary.push_str(&format!("{}    {e}\n", t.name))
                    }
                }
            }
            let _ = tx.send(Event::Finished(summary, failed));
        });
    }
    fn install_vendor(&mut self, i: usize, archive: Option<PathBuf>) {
        let t = &TOOLS[i];
        self.busy = true;
        self.folder = None;
        self.failed = false;
        self.log.clear();
        self.doing = if archive.is_some() {
            format!("Installing {} from the selected ZIP", t.name)
        } else {
            "Downloading and verifying FTK Imager. Complete the Exterro wizard when it opens."
                .into()
        };
        let root = self.root.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let installed = if let Some(file) = archive {
                crate::vendor::install_archive(&root, t, &file)
            } else {
                crate::vendor::install_ftk(&root, t)
            };
            let _ = tx.send(match installed {
                Ok(msg) => Event::Finished(msg, false),
                Err(e) => Event::Finished(e.to_string(), true),
            });
        });
    }
    fn start_job(&mut self, j: Job) {
        self.busy = true;
        self.failed = false;
        self.log.clear();
        self.folder = None;
        self.doing = if j.tool.id == "rclone" {
            "Acquisition open in separate console".into()
        } else {
            format!("Running {}", j.tool.name)
        };
        let stop = Stop::default();
        self.stop = Some(stop.clone());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(
                match j.run_with_folder(stop, |p| {
                    let _ = tx.send(Event::Folder(p));
                }) {
                    Ok(r) => Event::Report(r),
                    Err(e) => Event::Finished(e.to_string(), true),
                },
            );
        });
    }
    fn begin(&mut self) {
        let t = &TOOLS[self.selected];
        if !run::case_ok(&self.case) {
            self.error("Use a case ID with 1–64 letters, numbers, underscores or hyphens.");
            return;
        }
        let kind = t.modes[self.mode].1;
        if kind != Input::None && !run::local(&self.input) {
            self.error("Select a local evidence path first.");
            return;
        }
        let j = Job {
            tool: t,
            root: self.root.clone(),
            case: self.case.clone(),
            input: self.input.clone(),
            rule: self.rule.clone(),
            mode: self.mode,
            install: self.installed[self.selected].clone(),
        };
        if t.source == Source::Builtin {
            self.start_job(j)
        } else {
            self.confirm = Some(Prompt::Run(Box::new(j)))
        }
    }
    fn sidebar(&mut self, ctx: &Context) {
        SidePanel::left("library")
            .exact_width(254.)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(NAV)
                    .inner_margin(Margin::symmetric(16, 18)),
            )
            .show(ctx, |ui| {
                let mut style = (**ui.style()).clone();
                style.visuals = Visuals::dark();
                style.visuals.extreme_bg_color = SUB;
                style.visuals.widgets.inactive.bg_stroke = Stroke::NONE;
                style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, MINT);
                style.visuals.selection.bg_fill = TEAL;
                ui.set_style(style);
                ui.horizontal(|ui| {
                    logo(ui);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.;
                        ui.label(bold("AllAITools", 21., WHITE));
                        ui.label(txt("FORENSIC WORKBENCH", 10.5, FADE));
                    });
                });
                ui.add_space(14.);
                ui.add(
                    TextEdit::singleline(&mut self.filter)
                        .desired_width(f32::INFINITY)
                        .hint_text(txt("Search tools", 14., FADE))
                        .margin(Margin::symmetric(11, 8)),
                );
                ui.add_space(9.);
                ui.horizontal(|ui| {
                    ui.label(bold("TOOL LIBRARY", 11., FADE));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(txt(TOOLS.len().to_string(), 12., FADE));
                    });
                });
                let query = self.filter.to_lowercase();
                let searching = !query.is_empty();
                let h = (ui.available_height() - 87.).max(120.);
                ui.allocate_ui(vec2(ui.available_width(), h), |ui| {
                    ScrollArea::vertical()
                        .max_height(h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 3.;
                            let mut found = false;
                            for (g, group) in GROUPS.iter().enumerate() {
                                let list = TOOLS
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, t)| {
                                        t.group == *group
                                            && (!searching
                                                || format!(
                                                    "{} {} {} {}",
                                                    t.name, t.id, t.group, t.detail
                                                )
                                                .to_lowercase()
                                                .contains(&query))
                                    })
                                    .collect::<Vec<_>>();
                                if list.is_empty() {
                                    continue;
                                }
                                found = true;
                                let expanded = self.group == Some(g) || searching;
                                let (rect, resp) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 33.),
                                    Sense::click(),
                                );
                                let p = ui.painter();
                                if resp.hovered() {
                                    p.rect_filled(rect, 5., SUB);
                                }
                                let c = rect.left_center() + vec2(10., 0.);
                                let offsets = if expanded {
                                    [vec2(-4., -2.), vec2(0., 2.), vec2(4., -2.)]
                                } else {
                                    [vec2(-2., -4.), vec2(2., 0.), vec2(-2., 4.)]
                                };
                                p.add(Shape::line(
                                    offsets.iter().map(|d| c + *d).collect(),
                                    Stroke::new(1.65_f32, if expanded { MINT } else { FADE }),
                                ));
                                p.text(
                                    rect.left_center() + vec2(25., 0.),
                                    Align2::LEFT_CENTER,
                                    group,
                                    FontId::proportional(14.5),
                                    if expanded { WHITE } else { FADE },
                                );
                                p.text(
                                    rect.right_center() - vec2(8., 0.),
                                    Align2::RIGHT_CENTER,
                                    list.len().to_string(),
                                    FontId::proportional(12.),
                                    FADE,
                                );
                                if resp.clicked() && !searching {
                                    self.group = if expanded { None } else { Some(g) }
                                }
                                if !expanded {
                                    continue;
                                }
                                for (i, t) in list {
                                    let active = !self.updates && i == self.selected;
                                    let (r, res) = ui.allocate_exact_size(
                                        vec2(ui.available_width(), 31.),
                                        Sense::click(),
                                    );
                                    if active || res.hovered() {
                                        ui.painter().rect_filled(
                                            r,
                                            5.,
                                            if active {
                                                Color32::from_rgb(25, 70, 77)
                                            } else {
                                                SUB
                                            },
                                        );
                                    }
                                    if active {
                                        ui.painter().rect_filled(
                                            Rect::from_min_size(
                                                r.min + vec2(0., 4.),
                                                vec2(3., 23.),
                                            ),
                                            2.,
                                            MINT,
                                        );
                                    }
                                    ui.painter().text(
                                        r.left_center() + vec2(26., 0.),
                                        Align2::LEFT_CENTER,
                                        t.name,
                                        FontId::proportional(14.),
                                        if active { MINT } else { WHITE },
                                    );
                                    let ready =
                                        self.installed[i].is_some() || t.source == Source::Builtin;
                                    ui.painter().circle_filled(
                                        r.right_center() - vec2(11., 0.),
                                        3.,
                                        if ready {
                                            MINT
                                        } else {
                                            Color32::from_rgb(70, 92, 113)
                                        },
                                    );
                                    if res.on_hover_text(t.detail).clicked() {
                                        self.selected = i;
                                        self.updates = false;
                                        self.mode = 0;
                                        self.group = Some(g);
                                        self.input.clear();
                                        self.rule.clear();
                                    }
                                }
                            }
                            if !found {
                                ui.label(txt("No matching tools", 14., FADE));
                            }
                        });
                });
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.horizontal(|ui| {
                        marker(ui, MINT);
                        ui.label(txt(
                            format!(
                                "{} ready   /   v{}",
                                self.installed.iter().flatten().count() + 2,
                                env!("CARGO_PKG_VERSION")
                            ),
                            12.,
                            FADE,
                        ));
                    });
                    if ui
                        .add_sized(
                            [ui.available_width(), 36.],
                            Button::new(txt(
                                "Updates & settings",
                                14.,
                                if self.updates { MINT } else { WHITE },
                            ))
                            .fill(SUB)
                            .corner_radius(6),
                        )
                        .clicked()
                    {
                        self.updates = true;
                    }
                });
            });
    }
    fn top(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(bold("CASE", 11., GREY));
            ui.add(
                TextEdit::singleline(&mut self.case)
                    .desired_width(136.)
                    .margin(Margin::symmetric(9, 8))
                    .hint_text("Case ID"),
            );
            if button(ui, "Case folder", false) {
                if run::case_ok(&self.case) {
                    self.open(self.root.join("Cases").join(&self.case))
                } else {
                    self.error("Enter a valid case ID first.")
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(txt(
                    if self.settings.auto {
                        "Auto-updates on"
                    } else {
                        "Manual updates"
                    },
                    13.,
                    GREY,
                ));
                marker(ui, if self.settings.auto { TEAL } else { GREY });
            });
        });
        ui.add_space(5.);
        ui.separator();
        ui.add_space(8.);
    }
    fn picker(ui: &mut Ui, value: &mut String, kind: Input, placeholder: &str) {
        ui.horizontal(|ui| {
            let space = match kind {
                Input::Either => 165.,
                _ => 96.,
            };
            let w = (ui.available_width() - space).max(120.);
            ui.add(
                TextEdit::singleline(value)
                    .desired_width(w - 18.)
                    .margin(Margin::symmetric(9, 9))
                    .hint_text(placeholder),
            );
            if kind != Input::Folder
                && button(ui, "File…", false)
                && let Some(p) = rfd::FileDialog::new().pick_file()
            {
                *value = p.display().to_string()
            }
            if matches!(kind, Input::Folder | Input::Either)
                && button(ui, "Folder…", false)
                && let Some(p) = rfd::FileDialog::new().pick_folder()
            {
                *value = p.display().to_string()
            }
        });
    }
    fn detail(&mut self, ui: &mut Ui) {
        let t = &TOOLS[self.selected];
        let installed = self.installed[self.selected].clone();
        let ready = t.source == Source::Builtin || installed.is_some();
        ui.label(bold(t.group.to_uppercase(), 11.5, TEAL));
        ui.horizontal(|ui| {
            ui.label(bold(t.name, 28., INK));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if let Some(i) = &installed {
                    i.version.clone()
                } else {
                    match t.source {
                        Source::Builtin => "Built in".into(),
                        Source::Local if crate::vendor::site(t.id).is_some() => {
                            "Not installed".into()
                        }
                        Source::Local => "Link required".into(),
                        _ => "Not installed".into(),
                    }
                };
                Frame::new()
                    .corner_radius(12)
                    .fill(if ready {
                        Color32::from_rgb(219, 243, 236)
                    } else {
                        Color32::from_rgb(227, 234, 242)
                    })
                    .inner_margin(Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.label(bold(label, 12., if ready { TEAL } else { GREY }));
                    });
            });
        });
        ui.label(txt(t.detail, 15., GREY));
        ui.add_space(9.);
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(bold("Action", 14., INK));
            if t.modes.len() > 1 {
                ComboBox::from_id_salt(("mode", t.id))
                    .width(ui.available_width())
                    .selected_text(txt(t.modes[self.mode].0, 15., INK))
                    .show_ui(ui, |ui| {
                        for (i, (name, _, _)) in t.modes.iter().enumerate() {
                            if ui.selectable_value(&mut self.mode, i, *name).changed() {
                                self.input.clear()
                            }
                        }
                    });
            } else {
                ui.label(txt(t.modes[0].0, 15., GREY));
            }
            let kind = t.modes[self.mode].1;
            if kind != Input::None {
                ui.add_space(3.);
                ui.label(bold(
                    if kind == Input::Folder {
                        "Evidence folder"
                    } else if kind == Input::Either {
                        "Evidence path"
                    } else {
                        "Evidence file"
                    },
                    14.,
                    INK,
                ));
                let placeholder = if t.id == "chats" {
                    "Drop conversations.json here or choose a file"
                } else {
                    "Drop a working copy here or enter its local path"
                };
                Self::picker(ui, &mut self.input, kind, placeholder);
                if kind == Input::Rule {
                    ui.label(bold("YARA rules", 14., INK));
                    Self::picker(
                        ui,
                        &mut self.rule,
                        Input::File,
                        "Select a trusted .yar or .yara file",
                    )
                }
            }
            ui.add_space(3.);
            ui.horizontal(|ui| {
                marker(
                    ui,
                    if t.source == Source::Builtin {
                        TEAL
                    } else {
                        Color32::from_rgb(189, 118, 23)
                    },
                );
                ui.label(txt(
                    if t.source == Source::Builtin {
                        "Offline  /  Runs inside AllAITools"
                    } else {
                        "External program  /  Network notice before launch"
                    },
                    13.,
                    GREY,
                ));
            });
            ui.add_space(3.);
            ui.separator();
            ui.add_space(2.);
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(!self.busy, |ui| {
                    if ready
                        && button(
                            ui,
                            if t.id == "rclone" {
                                "Start triage"
                            } else {
                                "Run tool"
                            },
                            true,
                        )
                    {
                        self.begin()
                    }
                    if t.managed()
                        && button(
                            ui,
                            if ready {
                                "Check release"
                            } else {
                                "Install latest"
                            },
                            !ready,
                        )
                    {
                        self.confirm = Some(Prompt::Install(self.selected))
                    }
                    if t.id=="ftk" && button(ui,"Download & install",!ready){
                        self.confirm=Some(Prompt::Ftk(self.selected))
                    }
                    if crate::vendor::site(t.id).is_some() && (!ready || t.id=="ftk")
                        && button(ui,if matches!(t.id,"kape"|"xways"){"Official download"}else{"Official site"},!ready && t.id!="ftk"){
                        self.confirm=Some(Prompt::Site(self.selected))
                    }
                    if matches!(t.id,"kape"|"xways") && button(ui,"Install ZIP…",false)
                        && let Some(file)=rfd::FileDialog::new().add_filter("Vendor archive",&["zip"]).pick_file(){
                        self.confirm=Some(Prompt::Archive(self.selected,file))
                    }
                    if t.id=="rea" && let Some(install)=installed.as_ref().filter(|i|i.managed)
                        && button(ui,"Export MCP config",false){
                        self.confirm=Some(Prompt::Mcp(install.clone()))
                    }
                    if t.source != Source::Builtin
                        && button(ui, "Link local", !ready && !t.managed() && crate::vendor::site(t.id).is_none())
                    {
                        self.confirm = Some(Prompt::Link(self.selected))
                    }
                });
                if let Some(ref i) = installed
                    && button(ui, "Tool folder", false)
                    && let Some(p) = i.path(&self.root).parent()
                {
                    self.open(p.into())
                }
            });
            if matches!(t.id,"kape"|"xways") && !ready {
                ui.label(txt("Get your authorized copy from the vendor, then install its ZIP or link the extracted executable.",13.,GREY));
            }
            if t.source != Source::Builtin {
                ui.label(txt(
                    format!(
                        "{}    /    {}",
                        if t.repo.is_empty() {
                            "Local software"
                        } else {
                            t.repo
                        },
                        t.exe
                    ),
                    12.,
                    GREY,
                ));
            }
        });
    }
    fn settings(&mut self, ui: &mut Ui) {
        ui.label(bold("Updates & settings", 26., INK));
        ui.label(txt("Managed tools are checked against their upstream releases. Linked programs stay under your control.",15.,GREY));
        ui.add_space(9.);
        card().show(ui,|ui|{
     ui.set_width(ui.available_width());
     let mut auto=self.settings.auto;
     if ui.add_enabled(!self.busy,Checkbox::new(&mut auto,bold("Automatically update the launcher and managed tools",15.,INK))).changed(){
       if auto{self.confirm=Some(Prompt::Automatic)}else{self.settings.auto=false;self.save()}
     }
     ui.label(txt("Checks on startup when due and every six hours while open. Rclone Triage follows the nightly channel. Updated launcher versions take effect on restart.",14.,GREY));
     ui.horizontal(|ui|{
      if ui.add_enabled_ui(!self.busy,|ui|button(ui,"Check all now",true)).inner{self.confirm=Some(Prompt::UpdateAll)}
      if button(ui,"Tools folder",false){self.open(self.root.join("Tools"))}
      if button(ui,"All cases",false){self.open(self.root.join("Cases"))}
     });
     ui.add_space(4.);ui.label(bold("Portable workspace",14.,INK));ui.label(txt(self.root.display().to_string(),13.,GREY));
     ui.label(txt("Each run saves a timestamped folder under Cases. Keep this folder on a trusted local drive. Reports can contain confidential information.",13.,GREY));
   });
        if button(ui, "Back to selected tool", false) {
            self.updates = false
        }
    }
    fn results(&mut self, ui: &mut Ui) {
        ui.add_space(10.);
        ui.horizontal(|ui| {
            ui.label(bold(
                if self.busy {
                    "Activity"
                } else {
                    "Latest result"
                },
                17.,
                INK,
            ));
            if self.failed {
                ui.label(bold("Needs review", 13., RED));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(p) = self.folder.clone()
                    && button(ui, "Open result folder", false)
                {
                    self.open(p)
                }
                if !self.log.is_empty() && button(ui, "Copy preview", false) {
                    ui.ctx().copy_text(self.log.clone())
                }
                if self.stop.is_some() && button(ui, "Stop", false) {
                    self.confirm = Some(Prompt::Stop)
                }
            });
        });
        let h = (ui.ctx().screen_rect().height() - ui.cursor().top() - 66.).clamp(108., 450.);
        Frame::new().fill(NAV).corner_radius(10).inner_margin(16).show(ui,|ui|{
    ui.set_width(ui.available_width());ui.set_min_height(h);
    if self.busy{
      ui.horizontal(|ui|{ui.add(Spinner::new().color(MINT));ui.label(txt(&self.doing,14.,MINT));});
      ui.label(txt("You can continue browsing the library while this finishes.",13.,FADE));
    }else if self.log.is_empty(){
      ui.horizontal(|ui|{marker(ui,MINT);ui.label(txt("Ready for your first run",14.,WHITE));});
      ui.label(txt("A preview will appear here. Full output and a run record are saved together.",14.,FADE));
      ui.add_space(5.);
      ui.label(RichText::new(format!("Cases  /  {}  /  <UTC time>-<tool>",self.case)).monospace().size(13.).color(MINT));
    }else{
      ScrollArea::vertical().id_salt("log").max_height(h).show(ui,|ui|{
         ui.add(Label::new(RichText::new(&self.log).font(FontId::monospace(13.)).color(WHITE)).selectable(true).wrap());
      });
    }
   });
    }
    fn modal(&mut self, ctx: &Context) {
        let Some(action) = self.confirm.take() else {
            return;
        };
        let (title,msg,go)=match &action{
    Prompt::Site(i)=>{let t=&TOOLS[*i];("Open the official download page?",format!("Your browser will contact the vendor for {}.\n\n{}\n\nComplete any license or registration steps there. Return here to install the ZIP or link {}. No evidence is sent by AllAITools.",t.name,crate::vendor::site(t.id).unwrap(),t.exe),"Open website")},
    Prompt::Ftk(_)=>("Download and install FTK Imager?",format!("Contact Exterro’s download service and Windows certificate services to verify version 8.3.1.6?\n\n{}\n\nAllAITools checks the SHA-256 and publisher. The Exterro wizard will open and may ask for administrator access. Review its terms before installing. This is a separate Windows installation.",crate::vendor::FTK_URL),"Download & install"),
    Prompt::Archive(i,p)=>("Install a local vendor ZIP?",format!("Install {} from this file?\n\n{}\n\nUse a verified vendor archive for which you have a license. AllAITools extracts it into Tools and records the executable hash. This replaces the active link. Nothing is launched.",TOOLS[*i].name,p.display()),"Install ZIP"),
    Prompt::Mcp(_)=>("Export REA configuration?", "Save or replace MCP\\rea.json with paths to the bundled Node runtime, REA server and Wireshark utilities. The profile enables artifact and saved-capture tools.\n\nThis export is offline. Importing it lets a client start REA and access local files outside the launcher. The client may use the internet and send results to its model. Use only trusted clients and check their permissions.".into(),"Export config"),
    Prompt::Run(j)=>("Before you launch",format!("{} may access the internet.\n\n{}\n\nOnly use trusted programs and working copies. The tool may write to its input location. Use a network-isolated host when complete offline control is required.\n\nRun {} for {}?",j.tool.name,j.tool.net_note(),j.tool.modes[j.mode].0,j.case),"Run once"),
    Prompt::Install(i)=>{
     let t=&TOOLS[*i];
     let extra=match t.source{Source::Rea=>"Node.js and npm packages will also be downloaded from nodejs.org and the npm registry.",Source::Python(_)=>"This installs uv, a managed Python runtime and dependencies from GitHub and PyPI. Only prebuilt Python packages are allowed.",_=>"The launcher checks the downloaded file against the published SHA-256."};
     ("Internet access required",format!("Check github.com/{} and download the latest compatible release of {} if needed?\n\n{extra}\n\nThis replaces any local link for this tool. No case files are sent by the updater.",t.repo,t.name),"Allow and install")
    }
    Prompt::UpdateAll|Prompt::Automatic=>("Allow release updates?",format!("{} The launcher will contact GitHub and its download servers. Managed Python and REA tools may also use PyPI, nodejs.org and npm.\n\nUpdates install automatically. No case files are sent by the updater. Tool runs still ask separately. You can disable automatic checks in settings.",if matches!(action,Prompt::Automatic){"Check now and every six hours while open."}else{"Check once and install available releases."}),"Allow updates"),
    Prompt::Link(i)=>("Link a trusted installation",format!("Choose {} for {}. Its file hash will be recorded. Local links do not receive managed updates. Confirm the source before running it.",TOOLS[*i].exe,TOOLS[*i].name),"Choose file"),
    Prompt::Stop=>("Stop running tool?","This stops the launched process. It may leave partial output. Use the tool’s own exit command for interactive acquisitions.".into(),"Stop process")
   };
        let mut accept = false;
        let mut cancel = false;
        let res = Modal::new(Id::new("consent"))
            .frame(card())
            .show(ctx, |ui| {
                ui.set_width(412.);
                ui.label(bold(title, 21., INK));
                ui.add_space(4.);
                ui.label(txt(msg, 15., GREY));
                ui.add_space(10.);
                ui.horizontal(|ui| {
                    accept = button(ui, go, true);
                    cancel = button(ui, "Cancel", false);
                });
            });
        if accept {
            match action {
                Prompt::Run(j) => self.start_job(*j),
                Prompt::Install(i) => self.check(Some(i)),
                Prompt::Site(i) => match crate::vendor::open_site(TOOLS[i].id) {
                    Ok(()) => {
                        self.folder = None;
                        self.failed = false;
                        self.log = format!(
                            "Opened the official {} page. Return here after downloading to install or link {}.",
                            TOOLS[i].name, TOOLS[i].exe
                        );
                    }
                    Err(e) => self.error(e),
                },
                Prompt::Ftk(i) => self.install_vendor(i, None),
                Prompt::Archive(i, p) => self.install_vendor(i, Some(p)),
                Prompt::Mcp(inst) => match crate::rea::export(&self.root, &inst) {
                    Ok((folder, json)) => {
                        self.failed = false;
                        self.log = json;
                        self.folder = Some(folder)
                    }
                    Err(e) => self.error(e),
                },
                Prompt::Automatic => {
                    self.settings.auto = true;
                    self.check(None)
                }
                Prompt::UpdateAll => self.check(None),
                Prompt::Stop => {
                    if let Some(s) = &self.stop {
                        s.store(true, Ordering::Relaxed)
                    }
                }
                Prompt::Link(i) => {
                    let t = &TOOLS[i];
                    let ext = t.exe.rsplit('.').next().unwrap();
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Program", &[ext])
                        .pick_file()
                    {
                        match Install::linked(&self.root, t, p) {
                            Ok(()) => {
                                self.installed[i] = Install::get(&self.root, t);
                                self.log = format!("Linked {} locally.", t.name);
                                self.folder = None;
                                self.failed = false
                            }
                            Err(e) => self.error(e),
                        }
                    }
                }
            }
        } else if !cancel && !res.should_close() {
            self.confirm = Some(action)
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        while let Ok(e) = self.rx.try_recv() {
            match e {
                Event::Folder(path) => {
                    self.folder = Some(path);
                    continue;
                }
                Event::Progress(s) => {
                    self.doing = s;
                    continue;
                }
                Event::Finished(s, failed) => {
                    self.log = s;
                    self.failed = failed;
                    self.installed = TOOLS.iter().map(|t| Install::get(&self.root, t)).collect()
                }
                Event::Report(r) => {
                    self.log = r.text;
                    self.folder = Some(r.dir);
                    self.failed = !r.ok
                }
            }
            self.busy = false;
            self.stop = None;
        }
        if self.settings.auto
            && !self.busy
            && self.confirm.is_none()
            && self.start.elapsed().as_secs() > 2
            && chrono::Utc::now().timestamp() - self.settings.last >= SIX_HOURS
        {
            self.check(None)
        }
        if !self.updates
            && self.confirm.is_none()
            && let Some(p) = ctx.input(|i| i.raw.dropped_files.first().and_then(|x| x.path.clone()))
        {
            self.input = p.display().to_string()
        }
        self.sidebar(ctx);
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(28, 18)),
            )
            .show(ctx, |ui| {
                self.top(ui);
                ScrollArea::vertical()
                    .id_salt("work")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.updates {
                            self.settings(ui)
                        } else {
                            self.detail(ui)
                        }
                        self.results(ui);
                    });
            });
        self.modal(ctx);
        ctx.request_repaint_after(if self.busy {
            Duration::from_millis(150)
        } else if self.settings.auto {
            Duration::from_secs(3)
        } else {
            Duration::from_secs(90)
        });
        #[cfg(feature = "preview")]
        self.preview(ctx);
    }
}
#[cfg(feature = "preview")]
impl App {
    fn preview(&mut self, ctx: &Context) {
        self.frame += 1;
        if self.frame == 6 {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(UserData::default()));
        }
        if let Some(image) = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let eframe::egui::Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        }) {
            let bytes = image
                .pixels
                .iter()
                .flat_map(|p| p.to_array())
                .collect::<Vec<_>>();
            image::save_buffer(
                self.root.join("preview.png"),
                &bytes,
                image.width() as u32,
                image.height() as u32,
                image::ColorType::Rgba8,
            )
            .unwrap();
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if self.frame > 200 {
            ctx.send_viewport_cmd(ViewportCommand::Close)
        }
        ctx.request_repaint_after(Duration::from_millis(50));
    }
}
