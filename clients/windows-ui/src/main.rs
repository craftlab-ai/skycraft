#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Frame, Layout, Margin, RichText, Sense, Stroke, Vec2, ViewportBuilder,
    ViewportCommand,
};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
#[cfg(windows)]
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};

const ORANGE: Color32 = Color32::from_rgb(255, 114, 70);
const ORANGE_HI: Color32 = Color32::from_rgb(255, 156, 115);
const SURFACE: Color32 = Color32::from_rgb(29, 31, 38);
const SUNKEN: Color32 = Color32::from_rgb(21, 23, 28);
const ELEVATED: Color32 = Color32::from_rgb(36, 38, 46);
const INK: Color32 = Color32::from_rgb(243, 244, 247);
const INK2: Color32 = Color32::from_rgb(164, 169, 181);
const INK3: Color32 = Color32::from_rgb(109, 115, 128);
fn hairline() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 22)
}
const GREEN: Color32 = Color32::from_rgb(56, 201, 139);
const AMBER: Color32 = Color32::from_rgb(255, 187, 46);
const RED: Color32 = Color32::from_rgb(255, 85, 119);

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Freefall")
            .with_inner_size([360.0, 640.0])
            .with_min_inner_size([360.0, 560.0])
            .with_resizable(false),
        ..Default::default()
    };
    eframe::run_native("Freefall", options, Box::new(|_cc| Ok(Box::<FreefallApp>::default())))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Onboarding,
    Home,
    History,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Mode {
    DryRun,
    Background,
    Guide,
}

impl Mode {
    fn arg(self) -> &'static str {
        match self {
            Self::DryRun => "dry-run",
            Self::Background => "background",
            Self::Guide => "guide",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::DryRun => "Dry-run",
            Self::Background => "Background",
            Self::Guide => "Guide",
        }
    }

    fn note(self) -> &'static str {
        match self {
            Self::DryRun => "Shows the plan. Nothing is clicked or typed.",
            Self::Background => "Acts only in the selected app. Your pointer stays put.",
            Self::Guide => "Explains and plans; it never sends input.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SettingsTab {
    General,
    Voice,
    Models,
    Safety,
    Shortcuts,
    Privacy,
    About,
}

impl SettingsTab {
    const ALL: [Self; 7] = [
        Self::General,
        Self::Voice,
        Self::Models,
        Self::Safety,
        Self::Shortcuts,
        Self::Privacy,
        Self::About,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Voice => "Voice",
            Self::Models => "Models",
            Self::Safety => "Safety",
            Self::Shortcuts => "Shortcuts",
            Self::Privacy => "Privacy",
            Self::About => "About",
        }
    }
}

#[derive(Clone)]
struct HistoryItem {
    title: String,
    answer: String,
    mode: Mode,
    outcome: String,
    elapsed: Duration,
    finished_at: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct PersistedState {
    version: u32,
    onboarding_completed: bool,
    onboarding_step: usize,
    share_consent: bool,
    mode: Mode,
    private_app: String,
    recent: Vec<PersistedHistoryItem>,
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            version: 1,
            onboarding_completed: false,
            onboarding_step: 0,
            share_consent: false,
            mode: Mode::DryRun,
            private_app: String::new(),
            recent: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct PersistedHistoryItem {
    title: String,
    answer: String,
    mode: Mode,
    outcome: String,
    elapsed_ms: u64,
    finished_at: u64,
}

struct FreefallApp {
    page: Page,
    onboarding_step: usize,
    onboarding_completed: bool,
    share_consent: bool,
    draft: String,
    private_app: String,
    mode: Mode,
    settings_tab: SettingsTab,
    history_query: String,
    history_selection: Option<usize>,
    answer: Option<String>,
    current_task: Option<String>,
    task_log: Vec<String>,
    recent: Vec<HistoryItem>,
    error: Option<String>,
    child: Option<Child>,
    started_at: Option<Instant>,
    receiver: Receiver<String>,
    sender: Sender<String>,
    key_saved: bool,
    last_page: Option<Page>,
    persisted_snapshot: String,
    #[cfg(windows)]
    tray_icon: Option<TrayIcon>,
    #[cfg(windows)]
    window_visible: bool,
    #[cfg(windows)]
    tray_anchor: Option<(f64, f64, u32, u32)>,
    quit_requested: bool,
}

impl Default for FreefallApp {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel();
        let persisted = load_persisted_state();
        let page = if persisted.onboarding_completed {
            Page::Home
        } else {
            Page::Onboarding
        };
        Self {
            page,
            onboarding_step: persisted.onboarding_step.min(2),
            onboarding_completed: persisted.onboarding_completed,
            share_consent: persisted.share_consent,
            draft: String::new(),
            private_app: persisted.private_app,
            mode: persisted.mode,
            settings_tab: SettingsTab::General,
            history_query: String::new(),
            history_selection: None,
            answer: None,
            current_task: None,
            task_log: Vec::new(),
            recent: persisted
                .recent
                .into_iter()
                .map(|item| HistoryItem {
                    title: item.title,
                    answer: item.answer,
                    mode: item.mode,
                    outcome: item.outcome,
                    elapsed: Duration::from_millis(item.elapsed_ms),
                    finished_at: item.finished_at,
                })
                .collect(),
            error: None,
            child: None,
            started_at: None,
            receiver,
            sender,
            key_saved: mistral_key_is_saved(),
            last_page: None,
            persisted_snapshot: String::new(),
            #[cfg(windows)]
            tray_icon: create_tray_icon(),
            #[cfg(windows)]
            window_visible: true,
            #[cfg(windows)]
            tray_anchor: None,
            quit_requested: false,
        }
    }
}

impl eframe::App for FreefallApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.apply_theme(ctx);
        self.poll_child(ctx);
        #[cfg(windows)]
        self.poll_tray(ctx);
        if self.last_page != Some(self.page) {
            let size = match self.page {
                Page::Onboarding => Vec2::new(720.0, 700.0),
                Page::History => Vec2::new(780.0, 520.0),
                Page::Settings => Vec2::new(700.0, 560.0),
                Page::Home => Vec2::new(360.0, 640.0),
            };
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
            ctx.send_viewport_cmd(ViewportCommand::Resizable(self.page != Page::Home));
            self.last_page = Some(self.page);
        }
        if self.child.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        egui::CentralPanel::default()
            .frame(Frame::new().fill(SURFACE).inner_margin(Margin::same(14)))
            .show(ctx, |ui| match self.page {
                Page::Onboarding => self.onboarding(ui),
                Page::Home => self.home(ui, ctx),
                Page::History => self.history(ui, ctx),
                Page::Settings => self.settings(ui),
            });
        self.persist_if_changed();
    }
}

impl FreefallApp {
    #[cfg(windows)]
    fn poll_tray(&mut self, ctx: &egui::Context) {
        let mut show_window = false;
        if let Some(_tray_icon) = &self.tray_icon {
            while let Ok(event) = MenuEvent::receiver().try_recv() {
                match event.id.as_ref() {
                    "open_freefall" => show_window = true,
                    "quit_freefall" => {
                        self.quit_requested = true;
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    _ => {}
                }
            }
            while let Ok(event) = TrayIconEvent::receiver().try_recv() {
                match event {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        rect,
                        ..
                    }
                    | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        rect,
                        ..
                    } => {
                        self.tray_anchor = Some((rect.position.x, rect.position.y, rect.size.width, rect.size.height));
                        show_window = true;
                    }
                    _ => {}
                }
            }
        }
        if show_window {
            self.page = Page::Home;
            self.window_visible = true;
            let scale = ctx.pixels_per_point();
            if let Some(anchor) = self.tray_anchor
                && let Some(position) = tray_popup_position(anchor, [360.0, 640.0], scale)
            {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(position));
            }
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        if ctx.input(|input| input.viewport().close_requested()) && self.tray_icon.is_some() && !self.quit_requested {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            self.window_visible = false;
        }
        if self.tray_icon.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    fn persisted_state(&self) -> PersistedState {
        PersistedState {
            version: 1,
            onboarding_completed: self.onboarding_completed,
            onboarding_step: self.onboarding_step,
            share_consent: self.share_consent,
            mode: self.mode,
            private_app: self.private_app.clone(),
            recent: self
                .recent
                .iter()
                .map(|item| PersistedHistoryItem {
                    title: item.title.clone(),
                    answer: item.answer.clone(),
                    mode: item.mode,
                    outcome: item.outcome.clone(),
                    elapsed_ms: item.elapsed.as_millis().min(u64::MAX as u128) as u64,
                    finished_at: item.finished_at,
                })
                .collect(),
        }
    }

    fn persist_if_changed(&mut self) {
        let Ok(snapshot) = serde_json::to_string(&self.persisted_state()) else {
            return;
        };
        if snapshot == self.persisted_snapshot {
            return;
        }
        if save_persisted_state(&snapshot).is_ok() {
            self.persisted_snapshot = snapshot;
        }
    }

    fn apply_theme(&self, ctx: &egui::Context) {
        let mut style = (*ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.window_fill = SURFACE;
        style.visuals.panel_fill = SURFACE;
        style.visuals.extreme_bg_color = SUNKEN;
        style.visuals.faint_bg_color = ELEVATED;
        style.visuals.selection.bg_fill = ORANGE.gamma_multiply(0.34);
        style.visuals.selection.stroke = Stroke::new(1.0_f32, ORANGE_HI);
        style.visuals.widgets.noninteractive.bg_fill = SURFACE;
        style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, INK2);
        style.visuals.widgets.inactive.bg_fill = ELEVATED;
        style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, INK);
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(52, 55, 64);
        style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, INK);
        style.visuals.widgets.active.bg_fill = ORANGE;
        style.visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
        style.visuals.window_stroke = Stroke::new(1.0_f32, hairline());
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(10.0, 6.0);
        ctx.set_style(style);
    }

    fn onboarding(&mut self, ui: &mut egui::Ui) {
        top_bar(ui, "Set up Freefall", "Step-by-step setup");
        ui.add_space(10.0);
        let titles = [
            "Your assistant, in your control",
            "What Freefall shares",
            "Connect your model",
        ];
        let descriptions = [
            "Freefall can plan tasks from your screen and, in supported modes, act in Windows apps.",
            "While a task runs, your task text and captured screen images go to the configured model provider. Your current setup uses Mistral.",
            "Your Mistral key stays in your Windows user profile. Freefall never shows it in this window or adds it to the project.",
        ];
        ui.horizontal(|ui| {
            for index in 0..3 {
                let color = if index <= self.onboarding_step { ORANGE } else { INK3 };
                ui.add(
                    egui::ProgressBar::new(if index < self.onboarding_step {
                        1.0
                    } else if index == self.onboarding_step {
                        0.55
                    } else {
                        0.0
                    })
                    .desired_width(84.0)
                    .fill(color)
                    .text(""),
                );
            }
        });
        ui.add_space(30.0);
        ui.label(
            RichText::new(format!("STEP {} OF 3", self.onboarding_step + 1))
                .size(11.0)
                .color(INK3)
                .strong(),
        );
        ui.add_space(9.0);
        ui.label(
            RichText::new(titles[self.onboarding_step])
                .size(25.0)
                .color(INK)
                .strong(),
        );
        ui.add_space(12.0);
        ui.label(RichText::new(descriptions[self.onboarding_step]).size(14.0).color(INK2));
        ui.add_space(24.0);
        surface_card(ui, |ui| {
            if self.onboarding_step == 0 {
                ui.label(RichText::new("Start safely").color(INK).strong());
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Dry-run is selected by default. It returns a plan and does not click or type.")
                        .color(INK2),
                );
                ui.add_space(8.0);
                ui.label(RichText::new("The Windows build currently supports Dry-run, Guide, and private Background mode. Drive and Live voice are not available yet.").color(INK3).size(12.0));
            } else if self.onboarding_step == 1 {
                ui.label(RichText::new("Screen and model privacy").color(INK).strong());
                ui.add_space(8.0);
                ui.label(RichText::new("Mistral receives your task text and a screenshot while the task is running. The brain listens only on this PC. API use may incur charges.").color(INK2));
                ui.add_space(10.0);
                ui.checkbox(&mut self.share_consent, "I understand what is sent to Mistral");
            } else {
                ui.horizontal(|ui| {
                    status_dot(ui, self.key_saved, 8.0);
                    ui.label(
                        RichText::new(if self.key_saved {
                            "Mistral API key found"
                        } else {
                            "Mistral API key not found"
                        })
                        .color(if self.key_saved { GREEN } else { AMBER })
                        .strong(),
                    );
                });
                ui.add_space(8.0);
                ui.label(
                    RichText::new(if self.key_saved {
                        "The key is read from %USERPROFILE%\\.env. It is never displayed here."
                    } else {
                        "Add MISTRAL_API_KEY to %USERPROFILE%\\.env, then restart Freefall."
                    })
                    .color(INK2),
                );
            }
        });
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.horizontal(|ui| {
                if self.onboarding_step > 0 && ui.button("Back").clicked() {
                    self.onboarding_step -= 1;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if self.onboarding_step == 2 {
                        "Open Freefall"
                    } else {
                        "Continue"
                    };
                    if ui
                        .add_enabled(self.onboarding_step != 1 || self.share_consent, primary_button(label))
                        .clicked()
                    {
                        if self.onboarding_step == 2 {
                            self.onboarding_completed = true;
                            self.page = Page::Home;
                        } else {
                            self.onboarding_step += 1;
                        }
                    }
                });
            });
        });
    }

    fn home(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        top_bar(ui, "Freefall", if self.child.is_some() { "Working" } else { "Ready" });
        ui.add_space(8.0);
        if let Some(error) = &self.error {
            notice(ui, error, RED);
            ui.add_space(8.0);
        }
        if !self.share_consent {
            notice(
                ui,
                "Accept the Mistral screen-sharing notice in onboarding before starting a task.",
                AMBER,
            );
            ui.add_space(8.0);
        }
        if !self.key_saved {
            notice(
                ui,
                "Mistral API key not found. Add MISTRAL_API_KEY to %USERPROFILE%\\.env and restart Freefall to run tasks.",
                AMBER,
            );
            ui.add_space(8.0);
        }
        if let Some(answer) = self.answer.clone() {
            let mut dismiss = false;
            surface_card(ui, |ui| {
                ui.horizontal(|ui| {
                    section_label(ui, "Answer");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if link_button(ui, "Dismiss").clicked() {
                            dismiss = true;
                        }
                    });
                });
                ui.add_space(5.0);
                ui.label(RichText::new(answer).color(INK).size(13.0));
            });
            if dismiss {
                self.answer = None;
            }
            ui.add_space(8.0);
        }
        self.ask_field(ui);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            status_dot(ui, false, 6.0);
            ui.label(
                RichText::new("Text input is available; voice and Ctrl + Space are not supported yet.")
                    .color(INK3)
                    .size(10.5),
            );
        });
        ui.add_space(10.0);
        surface_card(ui, |ui| {
            ui.horizontal(|ui| {
                let modes = [Mode::DryRun, Mode::Background, Mode::Guide];
                for mode in modes {
                    let selected = self.mode == mode;
                    let button = egui::Button::new(RichText::new(mode.title()).size(11.5).color(if selected {
                        INK
                    } else {
                        INK2
                    }))
                    .fill(if selected {
                        Color32::from_rgb(51, 54, 63)
                    } else {
                        SUNKEN
                    })
                    .stroke(Stroke::new(0.5_f32, hairline()))
                    .corner_radius(CornerRadius::same(7));
                    if ui.add_sized([94.0, 28.0], button).clicked() {
                        self.mode = mode;
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new(self.mode.note()).color(INK2).size(11.0));
            if self.mode == Mode::Background {
                ui.add_space(7.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Private app").color(INK2).size(11.0));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.private_app)
                            .hint_text("e.g. notepad")
                            .desired_width(155.0),
                    );
                });
            }
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            section_label(ui, if self.child.is_some() { "Now" } else { "Recent" });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if link_button(ui, "See all").clicked() {
                    self.page = Page::History;
                }
            });
        });
        ui.add_space(5.0);
        egui::ScrollArea::vertical().max_height(205.0).show(ui, |ui| {
            if let Some(title) = self.current_task.clone() {
                self.activity_card(ui, &title, true);
                ui.add_space(6.0);
            }
            if self.recent.is_empty() && self.current_task.is_none() {
                surface_card(ui, |ui| {
                    ui.label(
                        RichText::new("Nothing yet. Ask Freefall to do something above.")
                            .color(INK2)
                            .size(12.0),
                    );
                });
            } else {
                for item in self.recent.iter().take(4).cloned().collect::<Vec<_>>() {
                    surface_card(ui, |ui| {
                        ui.horizontal(|ui| {
                            status_dot(ui, item.outcome == "Done", 7.0);
                            ui.vertical(|ui| {
                                ui.label(RichText::new(item.title).color(INK).strong().size(12.0));
                                ui.label(
                                    RichText::new(format!(
                                        "{} · {:.1}s",
                                        item.mode.title(),
                                        item.elapsed.as_secs_f32()
                                    ))
                                    .color(INK3)
                                    .size(10.5),
                                );
                            });
                        });
                        if !item.answer.is_empty() {
                            ui.add_space(5.0);
                            ui.label(RichText::new(item.answer).color(INK2).size(11.0));
                        }
                    });
                    ui.add_space(5.0);
                }
            }
        });
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.separator();
            ui.horizontal(|ui| {
                if link_button(ui, "History").clicked() {
                    self.page = Page::History;
                }
                if link_button(ui, "Settings").clicked() {
                    self.page = Page::Settings;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if link_button(ui, "Quit").clicked() {
                        self.quit_requested = true;
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    ui.label(
                        RichText::new(if self.child.is_some() {
                            "● Connected"
                        } else {
                            "● Local brain"
                        })
                        .color(if self.child.is_some() { GREEN } else { INK3 })
                        .size(10.0),
                    );
                });
            });
        });
    }

    fn ask_field(&mut self, ui: &mut egui::Ui) {
        let mut submit = false;
        surface_card(ui, |ui| {
            let input = ui.add(
                egui::TextEdit::singleline(&mut self.draft)
                    .hint_text("Ask Freefall to do something")
                    .desired_width(f32::INFINITY)
                    .margin(Vec2::new(4.0, 8.0)),
            );
            if input.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                submit = true;
            }
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("◉").color(ORANGE).size(14.0));
                ui.label(RichText::new("Text request").color(INK2).size(11.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.child.is_some() {
                        if ui
                            .add(egui::Button::new(RichText::new("■ Stop").color(INK)).fill(ELEVATED))
                            .clicked()
                        {
                            self.stop_task();
                        }
                    } else {
                        let ready = !self.draft.trim().is_empty() && self.share_consent && self.key_saved;
                        if ui.add_enabled(ready, primary_button("Ask")).clicked() {
                            submit = true;
                        }
                    }
                });
            });
        });
        if submit {
            self.start_task();
        }
    }

    fn activity_card(&mut self, ui: &mut egui::Ui, title: &str, active: bool) {
        surface_card(ui, |ui| {
            ui.horizontal(|ui| {
                status_dot(ui, active, 8.0);
                ui.label(RichText::new(title).color(INK).strong().size(12.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if active {
                        ui.label(RichText::new("RUNNING").color(ORANGE_HI).size(9.0).strong());
                    }
                });
            });
            ui.add_space(7.0);
            if self.task_log.is_empty() {
                ui.label(RichText::new("Waiting for the first plan…").color(INK3).size(11.0));
            } else {
                for line in self.task_log.iter().rev().take(5).rev() {
                    let (label, succeeded) = activity_display(line);
                    ui.horizontal(|ui| {
                        status_dot(ui, succeeded, 6.0);
                        ui.label(RichText::new(label).color(INK2).size(10.5));
                    });
                }
            }
        });
    }

    fn history(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        top_bar(ui, "History", "Tasks on this device");
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if link_button(ui, "← Freefall").clicked() {
                self.page = Page::Home;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.history_query)
                        .hint_text("Search tasks")
                        .desired_width(250.0),
                );
            });
        });
        ui.add_space(8.0);
        let query = self.history_query.trim().to_lowercase();
        let items = self
            .recent
            .iter()
            .filter(|item| item.title.to_lowercase().contains(&query))
            .cloned()
            .collect::<Vec<_>>();
        if items.is_empty() {
            surface_card(ui, |ui| {
                ui.label(
                    RichText::new(if query.is_empty() {
                        "No tasks yet"
                    } else {
                        "No tasks match your search"
                    })
                    .color(INK2),
                );
            });
            return;
        }

        if self.history_selection.is_none_or(|index| index >= items.len()) {
            self.history_selection = Some(0);
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let selected = self.history_selection.and_then(|index| items.get(index)).cloned();

        ui.columns(2, |columns| {
            let list = &mut columns[0];
            list.set_min_width(230.0);
            egui::ScrollArea::vertical().show(list, |ui| {
                for (group, label) in [(0, "Last 24 hours"), (1, "Previous 24 hours"), (2, "Earlier")] {
                    let group_items = items
                        .iter()
                        .enumerate()
                        .filter(|(_, item)| history_age_group(item.finished_at, now) == group)
                        .collect::<Vec<_>>();
                    if group_items.is_empty() {
                        continue;
                    }
                    section_label(ui, label);
                    ui.add_space(4.0);
                    for (index, item) in group_items {
                        let response = ui.selectable_label(
                            self.history_selection == Some(index),
                            format!(
                                "{}\n{} · {:.1}s",
                                item.title,
                                item.mode.title(),
                                item.elapsed.as_secs_f32()
                            ),
                        );
                        if response.clicked() {
                            self.history_selection = Some(index);
                        }
                    }
                    ui.add_space(8.0);
                }
            });

            let detail = &mut columns[1];
            if let Some(item) = selected {
                egui::ScrollArea::vertical().show(detail, |ui| {
                    ui.add_space(4.0);
                    ui.label(RichText::new(&item.title).size(19.0).strong().color(INK));
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!(
                            "{} · {} · {:.1}s",
                            item.outcome,
                            item.mode.title(),
                            item.elapsed.as_secs_f32()
                        ))
                        .color(INK2)
                        .size(11.0),
                    );
                    ui.add_space(16.0);
                    section_label(ui, "Result");
                    surface_card(ui, |ui| {
                        ui.label(
                            RichText::new(if item.answer.is_empty() {
                                "No response was recorded for this task."
                            } else {
                                &item.answer
                            })
                            .color(INK2),
                        );
                    });
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if ui.button("Replay in Dry-run").clicked() {
                            self.mode = Mode::DryRun;
                            self.draft = item.title.clone();
                            self.page = Page::Home;
                        }
                        if ui.button("Copy details").clicked() {
                            ctx.copy_text(format!(
                                "{}\n{} · {} · {:.1}s\n{}",
                                item.title,
                                item.outcome,
                                item.mode.title(),
                                item.elapsed.as_secs_f32(),
                                item.answer
                            ));
                        }
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Action-by-action timings are not available from the current Windows client.")
                            .size(10.5)
                            .color(INK3),
                    );
                });
            }
        });
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if link_button(ui, "← Freefall").clicked() {
                self.page = Page::Home;
            }
            ui.add_space(8.0);
            ui.label(RichText::new("Settings").size(19.0).strong().color(INK));
        });
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            for tab in SettingsTab::ALL {
                let selected = tab == self.settings_tab;
                let button =
                    egui::Button::new(
                        RichText::new(tab.label())
                            .size(11.0)
                            .color(if selected { INK } else { INK2 }),
                    )
                    .fill(if selected {
                        Color32::from_rgb(56, 59, 68)
                    } else {
                        SURFACE
                    })
                    .stroke(Stroke::new(0.5_f32, hairline()))
                    .corner_radius(CornerRadius::same(6));
                if ui.add(button).clicked() {
                    self.settings_tab = tab;
                }
            }
        });
        ui.add_space(12.0);
        egui::ScrollArea::vertical().show(ui, |ui| match self.settings_tab {
            SettingsTab::General => self.settings_general(ui),
            SettingsTab::Voice => self.settings_voice(ui),
            SettingsTab::Models => self.settings_models(ui),
            SettingsTab::Safety => self.settings_safety(ui),
            SettingsTab::Shortcuts => self.settings_shortcuts(ui),
            SettingsTab::Privacy => self.settings_privacy(ui),
            SettingsTab::About => self.settings_about(ui),
        });
    }

    fn settings_general(&mut self, ui: &mut egui::Ui) {
        section_label(ui, "Behaviour");
        surface_card(ui, |ui| {
            ui.label(RichText::new("Input mode").color(INK).strong());
            for mode in [Mode::DryRun, Mode::Background, Mode::Guide] {
                ui.selectable_value(&mut self.mode, mode, mode.title());
            }
            ui.add_space(8.0);
            ui.label(
                RichText::new("Dry-run is the safest default. Drive mode is not implemented in this build.")
                    .color(INK2)
                    .size(11.5),
            );
        });
        ui.add_space(12.0);
        section_label(ui, "Setup");
        surface_card(ui, |ui| {
            ui.label(RichText::new("Onboarding").color(INK).strong());
            ui.add_space(5.0);
            if ui.button("Run onboarding again").clicked() {
                self.onboarding_step = 0;
                self.onboarding_completed = false;
                self.share_consent = false;
                self.page = Page::Onboarding;
            }
        });
    }

    fn settings_voice(&mut self, ui: &mut egui::Ui) {
        section_label(ui, "Voice");
        surface_card(ui, |ui| {
            ui.horizontal(|ui| {
                status_dot(ui, false, 8.0);
                ui.label(
                    RichText::new("Voice input and spoken replies are not available in this Windows Rust build yet.")
                        .color(INK2),
                );
            });
            ui.add_space(8.0);
            ui.add_enabled(false, egui::Checkbox::new(&mut false, "Enable voice"));
            ui.label(
                RichText::new("This control will be connected when the Windows speech backend is ported.")
                    .color(INK3)
                    .size(11.0),
            );
        });
    }

    fn settings_models(&mut self, ui: &mut egui::Ui) {
        section_label(ui, "Brain");
        surface_card(ui, |ui| {
            ui.horizontal(|ui| {
                status_dot(ui, self.child.is_some(), 8.0);
                ui.label(
                    RichText::new(if self.child.is_some() {
                        "Task running"
                    } else {
                        "Connects when a task starts"
                    })
                    .color(INK),
                );
            });
            ui.add_space(9.0);
            ui.label(RichText::new("Provider and model").color(INK3).size(11.0));
            ui.label(RichText::new("Mistral · ministral-8b-2512").color(INK).strong());
            ui.add_space(7.0);
            ui.horizontal(|ui| {
                status_dot(ui, self.key_saved, 7.0);
                ui.label(
                    RichText::new(if self.key_saved {
                        "API key saved locally"
                    } else {
                        "API key not found"
                    })
                    .color(if self.key_saved { GREEN } else { AMBER })
                    .size(12.0),
                );
            });
            ui.add_space(5.0);
            ui.label(
                RichText::new("Key location: %USERPROFILE%\\.env. The key is never displayed in Freefall.")
                    .color(INK3)
                    .size(11.0),
            );
        });
    }

    fn settings_safety(&mut self, ui: &mut egui::Ui) {
        section_label(ui, "Safety");
        surface_card(ui, |ui| {
            ui.label(RichText::new("Dry-run").color(GREEN).strong());
            ui.label(RichText::new("Plans only. No app input is sent.").color(INK2));
            ui.add_space(8.0);
            ui.label(RichText::new("Background").color(INK).strong());
            ui.label(RichText::new("Requires a private target app; limits input to that app.").color(INK2));
            ui.add_space(8.0);
            ui.label(RichText::new("Guide").color(INK).strong());
            ui.label(RichText::new("Provides guidance without acting.").color(INK2));
            ui.add_space(8.0);
            ui.label(
                RichText::new("Drive mode is disabled until a consent and stop-control UI is ported.")
                    .color(AMBER)
                    .size(11.5),
            );
        });
    }

    fn settings_shortcuts(&mut self, ui: &mut egui::Ui) {
        section_label(ui, "Keyboard shortcuts");
        surface_card(ui, |ui| {
            ui.label(RichText::new("Stop everything").color(INK).strong());
            keycap(ui, "Esc Esc");
            ui.add_space(10.0);
            ui.label(
                RichText::new(
                    "Push to talk and global shortcut recording are not available in this Windows Rust build yet.",
                )
                .color(INK2),
            );
        });
    }

    fn settings_privacy(&mut self, ui: &mut egui::Ui) {
        section_label(ui, "What leaves this PC");
        surface_card(ui, |ui| {
            ui.label(RichText::new("While a task runs").color(INK).strong());
            ui.add_space(5.0);
            ui.label(RichText::new("Task text and captured screen images are sent to Mistral for planning. The brain server itself listens only on this PC.").color(INK2));
            ui.add_space(9.0);
            ui.label(RichText::new("Private mode").color(INK).strong());
            ui.label(
                RichText::new(
                    "Background mode requires a target app name. Other windows are excluded by the capture backend.",
                )
                .color(INK2),
            );
            ui.add_space(9.0);
            ui.label(
                RichText::new("Your API key is read from your user profile and is not stored in the repository.")
                    .color(INK3)
                    .size(11.0),
            );
        });
    }

    fn settings_about(&mut self, ui: &mut egui::Ui) {
        section_label(ui, "About Freefall");
        surface_card(ui, |ui| {
            ui.label(RichText::new("Freefall for Windows").color(INK).strong());
            ui.label(RichText::new("Rust desktop interface · Windows preview").color(INK2));
            ui.add_space(8.0);
            ui.label(
                RichText::new("Voice, Live, routines, MCP and some onboarding integrations are still being ported.")
                    .color(INK3)
                    .size(11.0),
            );
        });
    }

    fn start_task(&mut self) {
        let task = self.draft.trim().to_string();
        if task.is_empty() {
            return;
        }
        if !self.share_consent {
            self.error = Some("Accept the screen-sharing notice before starting a task.".into());
            return;
        }
        if !self.key_saved {
            self.error = Some("MISTRAL_API_KEY was not found in your Windows user profile.".into());
            return;
        }
        if self.mode == Mode::Background && self.private_app.trim().is_empty() {
            self.error = Some("Background mode needs a private target app name.".into());
            return;
        }
        let Some(client) = sibling_exe("freefall-windows.exe") else {
            self.error = Some("freefall-windows.exe is missing. Put it beside freefall-windows-app.exe.".into());
            return;
        };
        let mut command = Command::new(client);
        command
            .arg("--mode")
            .arg(self.mode.arg())
            .arg("--seconds")
            .arg("90")
            .arg("--text")
            .arg(&task)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if self.mode == Mode::Background {
            command.arg("--private").arg(self.private_app.trim());
        }
        match command.spawn() {
            Ok(mut child) => {
                self.pipe(child.stdout.take());
                self.pipe(child.stderr.take());
                self.error = None;
                self.answer = None;
                self.current_task = Some(task);
                self.task_log.clear();
                self.started_at = Some(Instant::now());
                self.child = Some(child);
                self.draft.clear();
            }
            Err(error) => self.error = Some(format!("Could not start the Windows client: {error}")),
        }
    }

    fn pipe(&self, stream: Option<impl Read + Send + 'static>) {
        if let Some(stream) = stream {
            let sender = self.sender.clone();
            thread::spawn(move || {
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    if sender.send(line).is_err() {
                        break;
                    }
                }
            });
        }
    }

    fn poll_child(&mut self, ctx: &egui::Context) {
        while let Ok(line) = self.receiver.try_recv() {
            if let Some(answer) = line.strip_prefix("say: ") {
                self.answer = Some(answer.to_string());
            }
            if line.starts_with("error:") || line.contains("cannot reach the brain") {
                self.error = Some(line.clone());
            }
            self.task_log.push(line);
            if self.task_log.len() > 16 {
                self.task_log.remove(0);
            }
        }
        let finished = self.child.as_mut().and_then(|child| child.try_wait().ok().flatten());
        if let Some(status) = finished {
            self.child = None;
            let elapsed = self.started_at.take().map(|start| start.elapsed()).unwrap_or_default();
            let title = self.current_task.take().unwrap_or_else(|| "Task".into());
            let answer = self.answer.clone().unwrap_or_default();
            self.recent.insert(
                0,
                HistoryItem {
                    title,
                    answer,
                    mode: self.mode,
                    outcome: if status.success() { "Done" } else { "Stopped" }.into(),
                    elapsed,
                    finished_at: SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs(),
                },
            );
            self.recent.truncate(100);
        }
        if self.child.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn stop_task(&mut self) {
        if let Some(child) = self.child.as_mut() {
            let _ = child.kill();
        }
    }
}

fn activity_display(line: &str) -> (String, bool) {
    if line.starts_with("session ") {
        ("Local brain session started".into(), true)
    } else if line.starts_with("capture:") {
        ("Screen capture processed".into(), true)
    } else if line.contains(" ok=true") {
        ("Action completed".into(), true)
    } else if line.contains(" ok=false") {
        ("Action failed".into(), false)
    } else if line.starts_with("say: ") {
        ("Freefall returned a response".into(), true)
    } else if line.starts_with("error:") || line.contains("cannot reach the brain") {
        (line.to_string(), false)
    } else if line.starts_with("stopped:") {
        ("Task stopped".into(), false)
    } else {
        (line.to_string(), false)
    }
}

fn history_age_group(finished_at: u64, now: u64) -> usize {
    match now.saturating_sub(finished_at) {
        age if age < 86_400 => 0,
        age if age < 172_800 => 1,
        _ => 2,
    }
}

#[cfg(windows)]
fn tray_popup_position(
    anchor: (f64, f64, u32, u32),
    popup_size_points: [f32; 2],
    pixels_per_point: f32,
) -> Option<[f32; 2]> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint};

    let (icon_x, icon_y, icon_width, icon_height) = anchor;
    let center = POINT {
        x: (icon_x + f64::from(icon_width) / 2.0).round() as i32,
        y: (icon_y + f64::from(icon_height) / 2.0).round() as i32,
    };
    let monitor = unsafe { MonitorFromPoint(center, MONITOR_DEFAULTTONEAREST) };
    if monitor.is_null() {
        return None;
    }
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 || pixels_per_point <= 0.0 {
        return None;
    }

    let work = info.rcWork;
    let scale = f64::from(pixels_per_point);
    let popup_width = f64::from(popup_size_points[0]) * scale;
    let popup_height = f64::from(popup_size_points[1]) * scale;
    let work_left = f64::from(work.left);
    let work_top = f64::from(work.top);
    let work_right = f64::from(work.right);
    let work_bottom = f64::from(work.bottom);
    let icon_center_x = icon_x + f64::from(icon_width) / 2.0;
    let below_y = icon_y + f64::from(icon_height) + 6.0;
    let above_y = icon_y - popup_height - 6.0;
    let popup_y = if below_y + popup_height <= work_bottom {
        below_y
    } else if above_y >= work_top {
        above_y
    } else {
        (work_bottom - popup_height).max(work_top)
    };
    let popup_x = (icon_center_x - popup_width / 2.0).clamp(work_left, (work_right - popup_width).max(work_left));

    Some([(popup_x / scale) as f32, (popup_y / scale) as f32])
}

#[cfg(windows)]
fn create_tray_icon() -> Option<TrayIcon> {
    let size = 32_u32;
    let mut rgba = vec![0_u8; (size * size * 4) as usize];
    let mark = [
        (16.0, 1.0),
        (30.0, 14.0),
        (25.0, 26.0),
        (16.0, 31.0),
        (7.0, 26.0),
        (2.0, 14.0),
    ];
    for y in 0..size {
        for x in 0..size {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let mut inside = false;
            for index in 0..mark.len() {
                let (x1, y1) = mark[index];
                let (x2, y2) = mark[(index + 1) % mark.len()];
                if (y1 > py) != (y2 > py) && px < (x2 - x1) * (py - y1) / (y2 - y1) + x1 {
                    inside = !inside;
                }
            }
            if inside {
                let pixel = ((y * size + x) * 4) as usize;
                let highlight = ((px - 11.0) / 4.5).powi(2) + ((py - 11.0) / 6.0).powi(2);
                let color = if highlight < 1.0 {
                    [255, 183, 157, 255]
                } else {
                    [255, 114, 70, 255]
                };
                rgba[pixel..pixel + 4].copy_from_slice(&color);
            }
        }
    }
    let icon = Icon::from_rgba(rgba, size, size).ok()?;
    let menu = Menu::new();
    let open = MenuItem::with_id("open_freefall", "Open Freefall", true, None);
    let quit = MenuItem::with_id("quit_freefall", "Quit Freefall", true, None);
    menu.append_items(&[&open, &quit]).ok()?;
    TrayIconBuilder::new()
        .with_tooltip("Freefall")
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .build()
        .ok()
}

fn persisted_state_path() -> Option<PathBuf> {
    let root = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("LOCALAPPDATA"))
        .or_else(|| std::env::var_os("USERPROFILE"))
        .or_else(|| std::env::var_os("HOME"))?;
    Some(PathBuf::from(root).join("Freefall").join("windows-ui.json"))
}

fn load_persisted_state() -> PersistedState {
    let Some(path) = persisted_state_path() else {
        return PersistedState::default();
    };
    let Ok(contents) = std::fs::read_to_string(path) else {
        return PersistedState::default();
    };
    serde_json::from_str::<PersistedState>(&contents)
        .ok()
        .filter(|state| state.version == 1)
        .unwrap_or_default()
}

fn save_persisted_state(contents: &str) -> std::io::Result<()> {
    let Some(path) = persisted_state_path() else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "Could not find the Windows user data directory",
        ));
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, contents)
}

fn sibling_exe(name: &str) -> Option<PathBuf> {
    let path = std::env::current_exe().ok()?.parent()?.join(name);
    path.is_file().then_some(path)
}

fn mistral_key_is_saved() -> bool {
    if std::env::var("MISTRAL_API_KEY")
        .map(|key| !key.trim().is_empty())
        .unwrap_or(false)
    {
        return true;
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
    let Some(home) = home else {
        return false;
    };
    std::fs::read_to_string(PathBuf::from(home).join(".env"))
        .map(|contents| {
            contents.lines().any(|line| {
                line.trim()
                    .strip_prefix("MISTRAL_API_KEY=")
                    .is_some_and(|value| !value.trim().is_empty())
            })
        })
        .unwrap_or(false)
}

fn top_bar(ui: &mut egui::Ui, title: &str, status: &str) {
    ui.horizontal(|ui| {
        drop_mark(ui, 18.0);
        ui.label(RichText::new(title).color(INK).strong().size(16.0));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let color = if status == "Ready" || status == "Working" {
                GREEN
            } else {
                INK3
            };
            status_dot(ui, color == GREEN, 6.0);
            ui.label(RichText::new(status).color(INK2).size(11.0));
        });
    });
    ui.add_space(5.0);
    ui.separator();
}

fn drop_mark(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let center = rect.center();
    let points = vec![
        egui::pos2(center.x, rect.top()),
        egui::pos2(rect.right() - 1.0, center.y - 1.0),
        egui::pos2(center.x + size * 0.30, rect.bottom() - 1.0),
        egui::pos2(center.x - size * 0.30, rect.bottom() - 1.0),
        egui::pos2(rect.left() + 1.0, center.y - 1.0),
    ];
    ui.painter().add(egui::Shape::convex_polygon(
        points,
        ORANGE,
        Stroke::new(1.0_f32, Color32::from_rgb(255, 225, 212)),
    ));
}

fn status_dot(ui: &mut egui::Ui, ready: bool, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter()
        .circle_filled(rect.center(), size * 0.42, if ready { GREEN } else { INK3 });
}

fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text.to_ascii_uppercase()).size(10.5).color(INK3).strong());
}

fn surface_card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(SUNKEN)
        .stroke(Stroke::new(0.7_f32, hairline()))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(10))
        .show(ui, add);
}

fn notice(ui: &mut egui::Ui, text: &str, accent: Color32) {
    Frame::new()
        .fill(accent.gamma_multiply(0.10))
        .stroke(Stroke::new(0.8_f32, accent.gamma_multiply(0.45)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(9))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).color(INK2));
        });
}

fn primary_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).color(Color32::WHITE).strong().size(12.0))
        .fill(ORANGE)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(7))
}

fn link_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(INK2).size(11.5))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE),
    )
}

fn keycap(ui: &mut egui::Ui, text: &str) {
    Frame::new()
        .fill(ELEVATED)
        .stroke(Stroke::new(0.6_f32, hairline()))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(6, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).font(FontId::monospace(10.0)).color(INK2));
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persisted_state_round_trips_onboarding_settings_and_history() {
        let state = PersistedState {
            version: 1,
            onboarding_completed: true,
            onboarding_step: 2,
            share_consent: true,
            mode: Mode::Background,
            private_app: "notepad".into(),
            recent: vec![PersistedHistoryItem {
                title: "Open a document".into(),
                answer: "Document opened".into(),
                mode: Mode::Background,
                outcome: "Done".into(),
                elapsed_ms: 1_250,
                finished_at: 1_700_000_000,
            }],
        };

        let encoded = serde_json::to_string(&state).expect("state should serialize");
        let decoded: PersistedState = serde_json::from_str(&encoded).expect("state should deserialize");

        assert_eq!(decoded.version, 1);
        assert!(decoded.onboarding_completed);
        assert!(decoded.share_consent);
        assert_eq!(decoded.mode, Mode::Background);
        assert_eq!(decoded.private_app, "notepad");
        assert_eq!(decoded.recent.len(), 1);
        assert_eq!(decoded.recent[0].elapsed_ms, 1_250);
        assert!(!encoded.contains("MISTRAL_API_KEY"));
    }

    #[test]
    fn history_groups_by_recent_age_without_underflowing_future_dates() {
        let now = 200_000;
        assert_eq!(history_age_group(now - 30, now), 0);
        assert_eq!(history_age_group(now - 86_400, now), 1);
        assert_eq!(history_age_group(now - 172_800, now), 2);
        assert_eq!(history_age_group(now + 60, now), 0);
    }

    #[test]
    fn activity_events_are_presented_without_raw_status_codes() {
        assert_eq!(activity_display("cmd_2 ok=true"), ("Action completed".into(), true));
        assert_eq!(
            activity_display("cmd_3 ok=false refused"),
            ("Action failed".into(), false)
        );
        assert_eq!(
            activity_display("say: Done"),
            ("Freefall returned a response".into(), true)
        );
    }
}
