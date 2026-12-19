mod backend;

use backend::{Compositor, Mode, Monitor};
use eframe::egui;
use std::time::{Duration, Instant};

const ACCENT: egui::Color32 = egui::Color32::from_rgb(83, 220, 204);
const ERROR: egui::Color32 = egui::Color32::from_rgb(255, 128, 118);
/// Distance, in points on screen, at which a dragged display snaps to another.
const SNAP: f32 = 10.0;

enum Notice {
    Info(String),
    Error(String),
}

struct Drag {
    name: String,
    offset: egui::Vec2,
}

#[derive(Default)]
struct App {
    compositor: Option<Compositor>,
    monitors: Vec<Monitor>,
    /// Name of the selected display. Indexes change when displays come and go.
    selected: Option<String>,
    /// Edited copy of the selected display.
    draft: Option<Monitor>,
    drag: Option<Drag>,
    notice: Option<Notice>,
    /// Why the last scan failed. The inner value is `None` without a compositor.
    scan_error: Option<Option<String>>,
    last_poll: Option<Instant>,
    english: bool,
}

fn tr<'a>(english: bool, italian: &'a str, english_text: &'a str) -> &'a str {
    if english {
        english_text
    } else {
        italian
    }
}

/// Maps desktop coordinates to the drawing area, keeping every display visible.
struct View {
    scale: f32,
    origin: egui::Vec2,
}

impl View {
    fn fit(monitors: &[Monitor], area: egui::Rect) -> Self {
        let mut bounds = egui::Rect::NOTHING;
        for m in monitors.iter().filter(|m| m.arranged()) {
            bounds = bounds.union(Self::desktop_rect(m));
        }
        if !bounds.is_positive() {
            return Self {
                scale: 0.12,
                origin: area.center().to_vec2(),
            };
        }
        let scale = (area.width() * 0.7 / bounds.width())
            .min(area.height() * 0.6 / bounds.height())
            .clamp(0.005, 0.14);
        Self {
            scale,
            origin: area.center().to_vec2() - bounds.center().to_vec2() * scale,
        }
    }

    fn desktop_rect(m: &Monitor) -> egui::Rect {
        let (w, h) = m.logical_size();
        egui::Rect::from_min_size(
            egui::pos2(m.x as f32, m.y as f32),
            egui::vec2(w as f32, h as f32),
        )
    }

    fn rect(&self, m: &Monitor) -> egui::Rect {
        let r = Self::desktop_rect(m);
        egui::Rect::from_min_size(
            (r.min.to_vec2() * self.scale + self.origin).to_pos2(),
            r.size() * self.scale,
        )
    }
}

impl App {
    fn refresh(&mut self) {
        match backend::read() {
            Ok((compositor, monitors)) => {
                self.compositor = Some(compositor);
                self.scan_error = None;
                self.update_monitors(monitors);
            }
            Err(error) => {
                if error.is_none() {
                    self.compositor = None;
                }
                self.scan_error = Some(error);
            }
        }
        self.last_poll = Some(Instant::now());
    }

    /// Takes a new list, keeping the selection and any edit not applied yet.
    fn update_monitors(&mut self, monitors: Vec<Monitor>) {
        let edited = self.draft.is_some() && self.draft.as_ref() != self.selected_monitor();
        self.monitors = monitors;
        match self.selected_monitor() {
            None => {
                self.selected = None;
                self.draft = None;
            }
            Some(current) if !edited => self.draft = Some(current.clone()),
            Some(_) => {}
        }
    }

    fn selected_monitor(&self) -> Option<&Monitor> {
        let name = self.selected.as_ref()?;
        self.monitors.iter().find(|m| &m.name == name)
    }

    fn select(&mut self, name: &str) {
        if self.selected.as_deref() != Some(name) {
            self.selected = Some(name.to_string());
            self.draft = self.selected_monitor().cloned();
        }
    }

    fn apply(&mut self, target: &Monitor, snap: i32) {
        let Some(compositor) = self.compositor else {
            return;
        };
        let plan = backend::plan(&self.monitors, target, snap);
        let result = backend::apply(compositor, &self.monitors, &plan);
        if result.is_ok() {
            self.draft = None;
        }
        self.refresh();
        self.notice = Some(match result {
            Err(e) => Notice::Error(e),
            Ok(()) => {
                // Compositors silently correct or ignore values they cannot use.
                let exact = self.monitors.iter().any(|m| {
                    m.name == target.name
                        && m.mode.same_as(&plan[0].mode)
                        && (m.scale - plan[0].scale).abs() < 0.005
                        && (m.x, m.y) == (plan[0].x, plan[0].y)
                });
                let text = if exact {
                    tr(self.english, "Modifiche applicate", "Changes applied")
                } else {
                    tr(
                        self.english,
                        "Applicato, ma il compositor ha corretto alcuni valori",
                        "Applied, but the compositor adjusted some values",
                    )
                };
                Notice::Info(format!("{}: {text}", target.name))
            }
        });
    }

    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let (logo, _) =
                    ui.allocate_exact_size(egui::vec2(23.0, 23.0), egui::Sense::hover());
                let p = ui.painter();
                p.rect_filled(
                    egui::Rect::from_min_size(logo.min, egui::vec2(22.0, 22.0)),
                    6.0,
                    egui::Color32::from_rgb(35, 119, 115),
                );
                p.rect_filled(
                    egui::Rect::from_min_size(
                        logo.min + egui::vec2(5.0, 5.0),
                        egui::vec2(12.0, 12.0),
                    ),
                    3.0,
                    egui::Color32::from_rgb(117, 242, 219),
                );
                ui.label(
                    egui::RichText::new("ScreenManager")
                        .size(21.0)
                        .strong()
                        .color(egui::Color32::from_rgb(229, 236, 245)),
                );
                ui.separator();
                ui.label(heading("DISPLAY STUDIO"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let language = if self.english { "Italiano" } else { "English" };
                    if ui.button(language).clicked() {
                        self.english = !self.english;
                    }
                    if ui
                        .button(tr(self.english, "Scansiona", "Refresh"))
                        .clicked()
                    {
                        self.refresh();
                    }
                    let color = self.status_color();
                    let (dot, _) =
                        ui.allocate_exact_size(egui::vec2(9.0, 9.0), egui::Sense::hover());
                    ui.painter().circle_filled(dot.center(), 3.5, color);
                    let name = self
                        .compositor
                        .map_or(tr(self.english, "Non rilevato", "Not detected"), |c| {
                            c.name()
                        });
                    ui.label(
                        egui::RichText::new(format!(
                            "{}  /  {} DISPLAY",
                            name.to_uppercase(),
                            self.monitors.len()
                        ))
                        .small()
                        .color(color),
                    );
                });
            });
            ui.add_space(4.0);
        });
    }

    fn status_color(&self) -> egui::Color32 {
        if self.scan_error.is_some() {
            ERROR
        } else {
            ACCENT
        }
    }

    fn display_list(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("list")
            .resizable(false)
            .exact_width(208.0)
            .show(ctx, |ui| {
                ui.add_space(14.0);
                ui.label(heading("WORKSPACE"));
                ui.label(
                    egui::RichText::new(tr(self.english, "Schermi", "Displays"))
                        .size(23.0)
                        .strong(),
                );
                ui.add_space(6.0);
                ui.label(format!(
                    "{} {}",
                    self.monitors.len(),
                    tr(self.english, "COLLEGATI", "CONNECTED")
                ))
                .on_hover_text(tr(
                    self.english,
                    "Rilevamento automatico attivo",
                    "Automatic detection is active",
                ));
                ui.add_space(12.0);
                let mut clicked = None;
                for m in &self.monitors {
                    let selected = self.selected.as_ref() == Some(&m.name);
                    let color = if selected {
                        ACCENT
                    } else {
                        egui::Color32::from_rgb(74, 85, 104)
                    };
                    let text = format!("       {}\n       {}", m.name, summary(m, self.english));
                    let resp = ui.selectable_label(selected, text);
                    ui.painter().circle_filled(
                        egui::pos2(resp.rect.left() + 12.0, resp.rect.center().y),
                        3.0,
                        color,
                    );
                    if resp.clicked() {
                        clicked = Some(m.name.clone());
                    }
                }
                if let Some(name) = clicked {
                    self.select(&name);
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.label(
                        egui::RichText::new(tr(
                            self.english,
                            "AGGIORNAMENTO LIVE · 2s",
                            "LIVE UPDATE · 2s",
                        ))
                        .size(10.0)
                        .color(egui::Color32::GRAY),
                    );
                    let status = if self.scan_error.is_some() {
                        tr(self.english, "NON CONNESSO", "NOT CONNECTED")
                    } else {
                        tr(self.english, "CONNESSIONE ATTIVA", "CONNECTED")
                    };
                    ui.label(
                        egui::RichText::new(status)
                            .size(10.0)
                            .color(self.status_color()),
                    );
                });
            });
    }

    fn settings(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("settings")
            .resizable(false)
            .exact_width(245.0)
            .show(ctx, |ui| {
                ui.add_space(14.0);
                if let Some(mut draft) = self.draft.take() {
                    let apply = settings_form(ui, &mut draft, self.english);
                    self.draft = Some(draft.clone());
                    if apply {
                        self.apply(&draft, 0);
                    }
                } else {
                    ui.label(heading(tr(
                        self.english,
                        "NESSUN DISPLAY SELEZIONATO",
                        "NO DISPLAY SELECTED",
                    )));
                    ui.add_space(8.0);
                    ui.label(tr(
                        self.english,
                        "Seleziona uno schermo per visualizzare e modificare le sue impostazioni.",
                        "Select a display to view and change its settings.",
                    ));
                }
                let (text, color) = match (&self.scan_error, &self.notice) {
                    (Some(Some(e)), _) => (e.as_str(), ERROR),
                    (Some(None), _) => (
                        tr(
                            self.english,
                            "Avvia questa app dentro Hyprland o Niri.",
                            "Run this app inside Hyprland or Niri.",
                        ),
                        ERROR,
                    ),
                    (None, Some(Notice::Error(e))) => (e.as_str(), ERROR),
                    (None, Some(Notice::Info(text))) => (text.as_str(), ACCENT),
                    (None, None) => return,
                };
                ui.add_space(12.0);
                ui.label(egui::RichText::new(text).small().color(color));
            });
    }

    fn layout(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(tr(self.english, "Disposizione", "Layout"))
                        .size(23.0)
                        .strong(),
                );
                ui.label(
                    egui::RichText::new(tr(
                        self.english,
                        "·  trascina gli schermi per riposizionarli",
                        "·  drag displays to reposition them",
                    ))
                    .small()
                    .color(egui::Color32::GRAY),
                );
            });
            ui.add_space(8.0);
            let (area, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
            let painter = ui.painter_at(area);
            paint_grid(&painter, area);

            // `monitors` does not change during a drag, so neither does the view.
            let view = View::fit(&self.monitors, area);
            let mut dropped = None;
            for m in self.monitors.clone().iter().filter(|m| m.arranged()) {
                let home = view.rect(m);
                let response = ui.interact(
                    home.intersect(area),
                    ui.id().with(&m.name),
                    egui::Sense::click_and_drag(),
                );
                if response.clicked() || response.drag_started() {
                    self.select(&m.name);
                }
                if response.drag_started() {
                    self.drag = Some(Drag {
                        name: m.name.clone(),
                        offset: egui::Vec2::ZERO,
                    });
                }
                let mut rect = home;
                if let Some(drag) = self.drag.as_mut().filter(|d| d.name == m.name) {
                    drag.offset += response.drag_delta();
                    rect = home.translate(drag.offset);
                    if response.drag_stopped() {
                        let mut target = m.clone();
                        target.x += (drag.offset.x / view.scale).round() as i32;
                        target.y += (drag.offset.y / view.scale).round() as i32;
                        dropped = Some(target);
                    } else if !response.dragged() && !response.drag_started() {
                        // The drag ended without a release, for example on focus loss.
                        self.drag = None;
                        rect = home;
                    }
                }
                let active = self.selected.as_ref() == Some(&m.name);
                paint_monitor(&painter, rect, m, active);
            }
            if let Some(target) = dropped {
                self.drag = None;
                self.apply(&target, (SNAP / view.scale).round() as i32);
            }
        });
    }

    fn ui(&mut self, ctx: &egui::Context) {
        let stale = self
            .last_poll
            .is_none_or(|t| t.elapsed() > Duration::from_secs(2));
        if stale && self.drag.is_none() {
            self.refresh();
        }
        ctx.request_repaint_after(Duration::from_millis(500));
        self.top_bar(ctx);
        self.display_list(ctx);
        self.settings(ctx);
        self.layout(ctx);
    }
}

fn heading(text: &str) -> egui::RichText {
    egui::RichText::new(text)
        .small()
        .strong()
        .color(egui::Color32::GRAY)
}

fn summary(m: &Monitor, english: bool) -> String {
    if !m.enabled {
        return tr(english, "Spento", "Off").into();
    }
    let mode = mode_text(&m.mode);
    match &m.mirror {
        Some(source) => format!("{mode}\n       = {source}"),
        None => mode,
    }
}

fn mode_text(mode: &Mode) -> String {
    format!("{}x{} · {:.0} Hz", mode.width, mode.height, mode.refresh)
}

/// Shows the editable settings. Returns whether they should be applied.
fn settings_form(ui: &mut egui::Ui, m: &mut Monitor, english: bool) -> bool {
    ui.label(heading(tr(
        english,
        "PROPRIETÀ DISPLAY",
        "DISPLAY SETTINGS",
    )));
    ui.add_space(10.0);
    ui.label(egui::RichText::new(&m.name).size(21.0).strong());
    ui.label(
        egui::RichText::new(&m.description)
            .small()
            .color(egui::Color32::GRAY),
    );
    ui.add_space(18.0);
    if !m.enabled {
        ui.label(tr(
            english,
            "Questo schermo è spento. Attivalo dal compositor per modificarlo.",
            "This display is off. Turn it on from the compositor to edit it.",
        ));
        return false;
    }
    ui.label(heading(tr(english, "RISOLUZIONE", "RESOLUTION")));
    egui::ComboBox::from_id_salt("mode")
        .selected_text(m.mode.label())
        .width(205.0)
        .show_ui(ui, |ui| {
            for mode in &m.modes {
                ui.selectable_value(&mut m.mode, *mode, mode.label());
            }
        });
    ui.add_space(12.0);
    ui.label(heading(tr(
        english,
        "POSIZIONE DESKTOP",
        "DESKTOP POSITION",
    )));
    ui.add_enabled_ui(m.mirror.is_none(), |ui| {
        ui.horizontal(|ui| {
            ui.label("X");
            ui.add(egui::DragValue::new(&mut m.x).speed(10));
            ui.label("Y");
            ui.add(egui::DragValue::new(&mut m.y).speed(10));
        });
    });
    ui.add_space(12.0);
    ui.label(heading(tr(english, "SCALA UI", "UI SCALE")));
    // Clamp and round edits only, or showing a scale such as 1.3333 changes it.
    ui.add(
        egui::Slider::new(&mut m.scale, 0.5..=4.0)
            .step_by(0.05)
            .clamping(egui::SliderClamping::Edits)
            .suffix("×"),
    );
    ui.add_space(12.0);
    ui.label(heading(tr(english, "FREQUENZA", "REFRESH RATE")));
    ui.label(format!("{:.2} Hz", m.mode.refresh));
    ui.add_space(20.0);
    let text = egui::RichText::new(tr(english, "Applica modifiche", "Apply changes"))
        .strong()
        .color(egui::Color32::WHITE);
    let button = egui::Button::new(text).fill(egui::Color32::from_rgb(26, 139, 133));
    ui.add_sized([ui.available_width(), 40.0], button).clicked()
}

fn paint_grid(painter: &egui::Painter, area: egui::Rect) {
    painter.rect_filled(area, 12.0, egui::Color32::from_rgb(12, 15, 22));
    let stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(26, 32, 43));
    let mut x = area.left() + 16.0;
    while x < area.right() {
        painter.vline(x, area.y_range(), stroke);
        x += 24.0;
    }
    let mut y = area.top() + 16.0;
    while y < area.bottom() {
        painter.hline(area.x_range(), y, stroke);
        y += 24.0;
    }
}

fn paint_monitor(painter: &egui::Painter, rect: egui::Rect, m: &Monitor, active: bool) {
    let (fill, stroke) = if active {
        (
            egui::Color32::from_rgb(25, 75, 78),
            egui::Stroke::new(2.0_f32, ACCENT),
        )
    } else {
        (
            egui::Color32::from_rgb(27, 34, 47),
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(68, 82, 102)),
        )
    };
    // A small inset keeps adjacent displays visually apart.
    let rect = rect.shrink(1.5);
    painter.rect_filled(
        rect.translate(egui::vec2(0.0, 5.0)),
        10.0,
        egui::Color32::from_black_alpha(100),
    );
    painter.rect(rect, 10.0, fill, stroke);
    painter.circle_filled(rect.center_top() + egui::vec2(0.0, 10.0), 2.0, ACCENT);
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    painter.text(
        rect.center() - egui::vec2(0.0, 7.0),
        egui::Align2::CENTER_CENTER,
        &m.name,
        egui::FontId::proportional(16.0),
        egui::Color32::WHITE,
    );
    painter.text(
        rect.center() + egui::vec2(0.0, 14.0),
        egui::Align2::CENTER_CENTER,
        mode_text(&m.mode),
        egui::FontId::proportional(11.0),
        egui::Color32::from_rgb(157, 171, 191),
    );
}

fn set_theme(ctx: &egui::Context) {
    // The colors below are dark: do not follow a light system theme.
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        let visuals = &mut style.visuals;
        visuals.panel_fill = egui::Color32::from_rgb(15, 18, 26);
        visuals.window_fill = egui::Color32::from_rgb(20, 24, 34);
        visuals.extreme_bg_color = egui::Color32::from_rgb(11, 14, 21);
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(31, 37, 51);
        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(43, 53, 71);
        visuals.widgets.active.bg_fill = egui::Color32::from_rgb(38, 172, 164);
        visuals.selection.bg_fill = egui::Color32::from_rgb(33, 115, 123);
        style.spacing.item_spacing = egui::vec2(10.0, 9.0);
    });
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.ui(ctx);
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("screen-manager")
            .with_inner_size([900.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Screen Manager",
        options,
        Box::new(|cc| {
            set_theme(&cc.egui_ctx);
            Ok(Box::<App>::default())
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2, Event, PointerButton, Pos2};

    fn frame(app: &mut App, ctx: &egui::Context, events: Vec<Event>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(900.0, 620.0))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.ui(ctx));
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }
    }

    fn monitor(name: &str, x: i32, scale: f64) -> Monitor {
        let mode = Mode {
            width: 1920,
            height: 1080,
            refresh: 60.0,
        };
        Monitor {
            name: name.into(),
            mode,
            modes: vec![mode],
            x,
            scale,
            enabled: true,
            ..Default::default()
        }
    }

    fn app(monitors: Vec<Monitor>) -> App {
        App {
            monitors,
            last_poll: Some(Instant::now()),
            ..Default::default()
        }
    }

    #[test]
    fn showing_a_display_does_not_edit_it() {
        for scale in [1.3333334, 0.25, 5.0] {
            let mut app = app(vec![monitor("A", 0, scale)]);
            app.select("A");
            let ctx = egui::Context::default();
            for _ in 0..3 {
                frame(&mut app, &ctx, vec![]);
            }
            assert_eq!(app.draft.as_ref(), app.selected_monitor());
        }
    }

    #[test]
    fn selection_and_edits_survive_a_rescan() {
        let mut app = app(vec![monitor("A", 0, 1.0), monitor("B", 1920, 1.0)]);
        app.select("B");
        app.update_monitors(vec![monitor("B", 50, 1.0)]);
        assert_eq!(app.draft.as_ref().unwrap().x, 50);
        app.draft.as_mut().unwrap().scale = 2.0;
        app.update_monitors(vec![monitor("A", 0, 1.0), monitor("B", 70, 1.0)]);
        assert_eq!(app.draft.as_ref().unwrap().scale, 2.0);
        app.update_monitors(vec![monitor("A", 0, 1.0)]);
        assert!(app.selected.is_none() && app.draft.is_none());
    }

    #[test]
    fn dragging_follows_the_pointer() {
        let mut app = app(vec![monitor("A", 0, 1.0)]);
        let ctx = egui::Context::default();
        let start = pos2(440.0, 340.0);
        frame(&mut app, &ctx, vec![Event::PointerMoved(start)]);
        frame(&mut app, &ctx, vec![button(start, true)]);
        for step in 1..=10 {
            let to = start + vec2(5.0, 2.0) * step as f32;
            frame(&mut app, &ctx, vec![Event::PointerMoved(to)]);
        }
        let offset = app.drag.as_ref().expect("dragging").offset;
        assert!((offset - vec2(50.0, 20.0)).length() < 8.0, "{offset:?}");
        frame(
            &mut app,
            &ctx,
            vec![button(start + vec2(50.0, 20.0), false)],
        );
        assert!(app.drag.is_none());
    }

    /// Needs a throwaway compositor with two or more outputs and no pending work:
    /// it moves and rescales them. Run with `cargo test -- --ignored live`.
    #[test]
    #[ignore]
    fn live_apply() {
        let mut app = App::default();
        app.refresh();
        println!("{:?} {:?}", app.compositor, app.scan_error);
        assert!(app.scan_error.is_none());
        let last = app.monitors.iter().rfind(|m| m.arranged()).unwrap().clone();
        let others = |app: &App| -> Vec<(String, i32, i32)> {
            app.monitors
                .iter()
                .filter(|m| m.name != last.name)
                .map(|m| (m.name.clone(), m.x, m.y))
                .collect()
        };
        let before = others(&app);
        let mut target = last.clone();
        (target.x, target.y) = (-5000, -300);
        app.apply(&target, 0);
        for m in &app.monitors {
            println!("{m:?}");
        }
        assert!(matches!(&app.notice, Some(Notice::Info(t)) if t.contains("Modifiche applicate")));
        assert_eq!(others(&app), before);
        let mut target = app
            .monitors
            .iter()
            .find(|m| m.name == last.name)
            .unwrap()
            .clone();
        assert_eq!((target.x, target.y), (-5000, -300));
        assert_eq!(target.hypr, last.hypr);
        target.scale = 2.0;
        app.apply(&target, 0);
        assert!(matches!(&app.notice, Some(Notice::Info(t)) if t.contains("Modifiche applicate")));
    }
}
