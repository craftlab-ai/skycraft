#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke, Vec2,
    ViewportBuilder,
};

const BACKGROUND: Color32 = Color32::from_rgb(20, 22, 27);
const SURFACE: Color32 = Color32::from_rgb(29, 32, 39);
const SURFACE_HOVER: Color32 = Color32::from_rgb(39, 43, 52);
const TEXT: Color32 = Color32::from_rgb(239, 241, 245);
const MUTED: Color32 = Color32::from_rgb(154, 161, 174);
const FAINT: Color32 = Color32::from_rgb(107, 115, 130);
const ACCENT: Color32 = Color32::from_rgb(116, 147, 255);
const WARNING: Color32 = Color32::from_rgb(245, 190, 91);
const EDGE: Color32 = Color32::from_rgb(52, 57, 68);

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Skycraft")
            .with_inner_size([380.0, 690.0])
            .with_min_inner_size([340.0, 560.0])
            .with_resizable(true),
        ..Default::default()
    };
    eframe::run_native(
        "Skycraft",
        options,
        Box::new(|cc| Ok(Box::new(SkycraftApp::new(cc)))),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Home,
    History,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WorkMode {
    Preview,
    PrivateWindow,
    Guided,
}

impl WorkMode {
    const ALL: [Self; 3] = [Self::Preview, Self::PrivateWindow, Self::Guided];

    fn label(self) -> &'static str {
        match self {
            Self::Preview => "Preview",
            Self::PrivateWindow => "Private window",
            Self::Guided => "Guided",
        }
    }

    fn explanation(self) -> &'static str {
        match self {
            Self::Preview => "Review a proposed plan before anything can act.",
            Self::PrivateWindow => "Limit a future task to one selected app window.",
            Self::Guided => "Get step-by-step help without automated input.",
        }
    }
}

struct SkycraftApp {
    page: Page,
    mode: WorkMode,
    request: String,
    status_message: Option<String>,
    provider_name: String,
}

impl SkycraftApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = BACKGROUND;
        style.visuals.window_fill = SURFACE;
        style.visuals.extreme_bg_color = BACKGROUND;
        style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, MUTED);
        style.visuals.widgets.inactive.bg_fill = SURFACE;
        style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
        style.visuals.widgets.hovered.bg_fill = SURFACE_HOVER;
        style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
        style.visuals.widgets.active.bg_fill = ACCENT;
        style.spacing.item_spacing = Vec2::new(9.0, 9.0);
        cc.egui_ctx.set_style(style);

        Self {
            page: Page::Home,
            mode: WorkMode::Preview,
            request: String::new(),
            status_message: None,
            provider_name: "Not configured".to_owned(),
        }
    }

    fn home(&mut self, ui: &mut egui::Ui) {
        heading(
            ui,
            "What would you like help with?",
            "Start with a plan. You stay in control.",
        );
        ui.add_space(14.0);

        card(ui, |ui| {
            ui.label(
                RichText::new("YOUR REQUEST")
                    .size(10.0)
                    .strong()
                    .color(FAINT),
            );
            ui.add_space(7.0);
            let response = ui.add(
                egui::TextEdit::multiline(&mut self.request)
                    .hint_text("Describe a task…")
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
            let submit =
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Microphone setup is not available yet")
                        .size(10.0)
                        .color(FAINT),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            !self.request.trim().is_empty(),
                            primary_button("Review request"),
                        )
                        .clicked()
                        || submit
                    {
                        self.review_request();
                    }
                });
            });
        });

        ui.add_space(12.0);
        ui.label(RichText::new("WORK STYLE").size(10.0).strong().color(FAINT));
        ui.horizontal_wrapped(|ui| {
            for mode in WorkMode::ALL {
                let selected = self.mode == mode;
                let fill = if selected {
                    ACCENT.gamma_multiply(0.22)
                } else {
                    SURFACE
                };
                let stroke = if selected { ACCENT } else { EDGE };
                let button =
                    egui::Button::new(RichText::new(mode.label()).size(11.0).color(if selected {
                        TEXT
                    } else {
                        MUTED
                    }))
                    .fill(fill)
                    .stroke(Stroke::new(1.0_f32, stroke))
                    .corner_radius(CornerRadius::same(8));
                if ui.add(button).clicked() {
                    self.mode = mode;
                }
            }
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new(self.mode.explanation())
                .size(11.0)
                .color(MUTED),
        );

        ui.add_space(14.0);
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("ENGINE STATUS")
                        .size(10.0)
                        .strong()
                        .color(FAINT),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new("NOT CONNECTED")
                            .size(9.0)
                            .strong()
                            .color(WARNING),
                    );
                });
            });
            ui.add_space(8.0);
            ui.label(
                RichText::new("Requests are not sent or executed in this build.")
                    .size(12.0)
                    .color(TEXT),
            );
            ui.label(
                RichText::new(
                    "No screen capture, network request, click, or keystroke will happen.",
                )
                .size(10.5)
                .color(MUTED),
            );
        });

        if let Some(message) = &self.status_message {
            ui.add_space(10.0);
            card(ui, |ui| {
                ui.label(RichText::new(message).size(11.0).color(WARNING));
            });
        }

        ui.add_space(14.0);
        ui.label(
            RichText::new("RECENT ACTIVITY")
                .size(10.0)
                .strong()
                .color(FAINT),
        );
        ui.add_space(5.0);
        card(ui, |ui| {
            ui.label(RichText::new("Nothing has run yet").size(12.0).color(TEXT));
            ui.label(
                RichText::new("Completed tasks will appear here after the engine is implemented.")
                    .size(10.5)
                    .color(MUTED),
            );
        });
    }

    fn review_request(&mut self) {
        if self.request.trim().is_empty() {
            return;
        }
        self.status_message = Some(
            "This clean-room build has no task engine yet; the request stayed on this device and was not sent.".to_owned(),
        );
    }

    fn history(&self, ui: &mut egui::Ui) {
        heading(ui, "Activity", "A local record of completed work");
        ui.add_space(16.0);
        card(ui, |ui| {
            ui.label(
                RichText::new("No activity yet")
                    .size(13.0)
                    .strong()
                    .color(TEXT),
            );
            ui.add_space(5.0);
            ui.label(RichText::new("History will use real engine events and timings; this screen does not invent task data.").size(11.0).color(MUTED));
        });
    }

    fn settings(&self, ui: &mut egui::Ui) {
        heading(ui, "Preferences", "Configure Skycraft on this device");
        ui.add_space(14.0);
        section(ui, "MODEL PROVIDER", |ui| {
            ui.label(RichText::new(&self.provider_name).size(12.0).color(TEXT));
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Provider setup will be added with secure Windows credential storage.",
                )
                .size(10.5)
                .color(MUTED),
            );
        });
        ui.add_space(10.0);
        section(ui, "PRIVACY", |ui| {
            ui.label(
                RichText::new("No screen data or request text is sent in this build.")
                    .size(11.0)
                    .color(TEXT),
            );
        });
        ui.add_space(10.0);
        section(ui, "CAPABILITIES", |ui| {
            ui.label(RichText::new("Voice, shortcuts, screen capture, app control, routines, and integrations are not connected yet.").size(11.0).color(MUTED));
        });
    }
}

impl eframe::App for SkycraftApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(Frame::new().fill(BACKGROUND).inner_margin(Margin::same(16)))
            .show(ctx, |ui| {
                self.header(ui);
                ui.add_space(12.0);
                match self.page {
                    Page::Home => self.home(ui),
                    Page::History => self.history(ui),
                    Page::Settings => self.settings(ui),
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.add_space(6.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        nav_button(ui, &mut self.page, Page::Home, "Home");
                        nav_button(ui, &mut self.page, Page::History, "Activity");
                        nav_button(ui, &mut self.page, Page::Settings, "Preferences");
                    });
                });
            });
    }
}

impl SkycraftApp {
    fn header(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("skycraft").size(19.0).strong().color(TEXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("LOCAL PREVIEW")
                        .size(9.0)
                        .strong()
                        .color(FAINT),
                );
            });
        });
        ui.add_space(3.0);
        ui.label(
            RichText::new("A desktop assistant, designed around your control")
                .size(10.5)
                .color(MUTED),
        );
    }
}

fn heading(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).size(18.0).strong().color(TEXT));
    ui.add_space(3.0);
    ui.label(RichText::new(subtitle).size(10.5).color(MUTED));
}

fn card(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0_f32, EDGE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12))
        .show(ui, contents);
}

fn section(ui: &mut egui::Ui, title: &str, contents: impl FnOnce(&mut egui::Ui)) {
    card(ui, |ui| {
        ui.label(RichText::new(title).size(9.5).strong().color(FAINT));
        ui.add_space(6.0);
        contents(ui);
    });
}

fn primary_button(label: &str) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(label.to_owned())
            .strong()
            .color(Color32::WHITE),
    )
    .fill(ACCENT)
    .corner_radius(CornerRadius::same(8))
}

fn nav_button(ui: &mut egui::Ui, page: &mut Page, target: Page, label: &str) {
    let active = *page == target;
    let button =
        egui::Button::new(
            RichText::new(label)
                .size(10.0)
                .color(if active { TEXT } else { MUTED }),
        )
        .fill(if active { SURFACE_HOVER } else { BACKGROUND })
        .stroke(Stroke::new(1.0_f32, if active { EDGE } else { BACKGROUND }))
        .corner_radius(CornerRadius::same(7));
    if ui.add(button).clicked() {
        *page = target;
    }
}
