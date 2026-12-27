use crate::engine::{lock, Bind, Shared, State};
use crate::logic::*;
use crate::preview::{Preview, Request, Status};
use crate::theme::*;
use crate::{sys, win};
use eframe::egui::{self, pos2, vec2, Color32, Rect, RichText, Sense, Stroke, StrokeKind, Ui};
use std::collections::HashMap;
use std::time::{Duration, Instant};

const SWATCH: [[u8; 3]; 8] = [[24, 24, 24], [64, 64, 64], [128, 128, 128], [208, 208, 208],
    [196, 64, 56], [80, 158, 72], [60, 100, 190], [198, 168, 110]];
const MODES: [(&str, &str); 4] = [("contains", "Заголовок содержит"), ("exact", "Заголовок целиком"),
    ("regex", "Регулярное выражение"), ("exe", "Имя .exe")];

#[derive(PartialEq)]
enum Tab { Studio, Rules, Io }

#[derive(Clone)]
enum Target { Profile(String), Preset(String), NewGame, AddRule(String) }

enum Dialog {
    Pick { target: Target, query: String, apps: Vec<(String, String)> },
    Rename { id: String, name: String, auto: bool },
    RenamePreset { id: String, name: String },
    Copy { preset: String, to: usize, mv: bool },
    ClearKeys(String),
    DeleteProfile(String),
    DeletePreset(String),
    Error(String),
}

enum Act {
    Select(usize), Activate(String), Reset, Capture(Bind), ClearKey(Bind), Move(usize, usize),
    AddPreset, Cycle(String, bool), DeletePreset(String), Duplicate, DeleteProfile, DeleteRule(String, String),
    AddRule(String, String, &'static str), Open(Dialog), SetProgram(Target, Option<String>),

    UnlockGamma, ExportPreset(String), ExportProfile, ExportConfig, CopyCode, ImportFile, ImportText, Reload,
}

pub struct App {
    shared: Shared,
    tab: Tab,
    search: String,
    name_edit: (String, String),
    dialog: Option<Dialog>,
    rule_edit: HashMap<String, (String, usize)>,
    import: String,
    dirty: bool,
    browse: Option<Target>,

    preview: Preview,

    peek: bool,

    wanted: Option<[usize; 2]>,

    zoom: bool,
    hide_after: Option<u8>,
    system: Option<SystemInfo>,
}

struct SystemInfo { at: Instant, monitors: Vec<sys::Monitor>, autostart: bool, unlocked: bool }

fn title(text: impl Into<String>) -> RichText { RichText::new(text).font(head(18.0)).color(TEXT) }
fn strong(text: impl Into<String>) -> RichText { RichText::new(text).font(semi(BODY)).color(TEXT) }
fn hint(text: impl Into<String>) -> RichText { RichText::new(text).size(SMALL).color(TEXT_SEC) }

fn field(ui: &mut Ui, text: &str) -> egui::Response {
    ui.allocate_ui_with_layout(vec2(150.0, 32.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(150.0);
        ui.label(RichText::new(text).color(TEXT_SEC))
    }).inner
}

fn dialog_buttons(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.add_space(6.0);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), add);
}

fn apps_text(rules: &[Rule]) -> String {
    rules.iter().map(|r| r.pattern.as_str()).collect::<Vec<_>>().join(", ")
}

fn summary(pre: &Preset) -> String {
    if pre.use_driver_default { return "Обычный цвет, без изменений".into(); }
    let v = pre.values;
    let mut parts = Vec::new();
    if pre.temperature_enabled.unwrap_or(true) {
        if let Some(kelvin) = v.temperature.filter(|&k| k != 6500.0) { parts.push(format!("{kelvin:.0} K")); }
    }
    if let Some(x) = v.brightness.filter(|&x| x != 0.0) { parts.push(format!("яркость {x:+.0}")); }
    if let Some(x) = v.hue.filter(|&x| x != 0.0) { parts.push(format!("оттенок {x:+.0}")); }
    if let Some(x) = v.contrast.filter(|&x| x != 100.0) { parts.push(format!("контраст {x:.0}")); }
    if let Some(x) = v.saturation.filter(|&x| x != 100.0) { parts.push(format!("насыщенность {x:.0}")); }
    if let Some(x) = v.gamma.filter(|&x| x != 1.0) { parts.push(format!("гамма {x:.1}")); }
    if parts.is_empty() { "Без изменений цвета".into() } else { parts.join(", ") }
}

fn on_screen(s: &State) -> Option<String> {
    let id = s.applied.as_ref()?;
    s.cfg.profiles.iter()
        .find_map(|p| p.presets.iter().find(|x| x.id == *id).map(|x| format!("{}, {}", p.name, x.name)))
}

fn bind_control(ui: &mut Ui, s: &State, hotkey: &Option<Hotkey>, bind: Bind, acts: &mut Vec<Act>, reversed: bool) {
    const REMOVE: &str = "Убрать клавишу";
    let capturing = s.capture.as_ref() == Some(&bind);
    let mut remove = false;
    if reversed {
        if hotkey.is_some() {
            remove = icon_button(ui, Tone::Quiet, Icon::Close, REMOVE).clicked();
        } else {
            ui.add_space(32.0 + ui.spacing().item_spacing.x);
        }
    }
    if keycap(ui, hotkey.as_ref().map(|h| h.name.as_str()), capturing).clicked() { acts.push(Act::Capture(bind.clone())); }
    if !reversed && hotkey.is_some() { remove = icon_button(ui, Tone::Quiet, Icon::Close, REMOVE).clicked(); }
    if remove { acts.push(Act::ClearKey(bind)); }
}

fn gamma_curve(ui: &mut Ui, gamma: f64) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 96.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 2, BG);
    for q in [0.25, 0.5, 0.75] {
        let (x, y) = (rect.left() + q * rect.width(), rect.top() + q * rect.height());
        painter.vline(x, rect.y_range(), Stroke::new(1.0_f32, CARD));
        painter.hline(rect.x_range(), y, Stroke::new(1.0_f32, CARD));
    }
    painter.line_segment([rect.left_bottom(), rect.right_top()], Stroke::new(1.0_f32, LINE_STRONG));
    let points = (0..=48).map(|i| {
        let x = i as f32 / 48.0;
        pos2(rect.left() + x * rect.width(), rect.bottom() - x.powf(1.0 / gamma as f32) * rect.height())
    });
    painter.add(egui::Shape::line(points.collect(), Stroke::new(2.0_f32, ACCENT)));
}

fn frame_limit(area: egui::Vec2) -> [usize; 2] {
    let step = |v: f32, step: usize, cap: usize| (v.max(1.0) as usize).div_ceil(step).saturating_mul(step).min(cap);
    [step(area.x, 160, 1920), step(area.y, 90, 1080)]
}

impl App {
    pub fn new(cc: &eframe::CreationContext, shared: Shared, start_hidden: bool) -> Self {
        let ctx = &cc.egui_ctx;
        install(ctx);
        App { preview: Preview::new(ctx), peek: false, wanted: None, zoom: false, hide_after: start_hidden.then_some(2), shared, tab: Tab::Studio, search: String::new(), name_edit: Default::default(), dialog: None,
            rule_edit: HashMap::new(), import: String::new(), dirty: false, browse: None, system: None }
    }

    fn profiles_panel(&mut self, ui: &mut Ui, s: &mut State, acts: &mut Vec<Act>) {
        let footer = egui::Frame::new().inner_margin(egui::Margin { left: 4, right: 0, top: 10, bottom: 0 });
        egui::TopBottomPanel::bottom("auto_switch").frame(footer).show_inside(ui, |ui| {
            toggle(ui, &mut s.auto, "Автопереключение");
        });
        ui.label(RichText::new("Игры и программы").font(semi(BODY)).color(TEXT_SEC));

        let tone = if s.cfg.profiles.is_empty() { Tone::Primary } else { Tone::Secondary };
        if wide_button(ui, tone, Icon::Plus, "Добавить игру").clicked() {
            acts.push(Act::Open(Dialog::Pick { target: Target::NewGame, query: String::new(), apps: sys::running_apps() }));
        }
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Поиск")
            .margin(egui::Margin::symmetric(10, 7)).desired_width(f32::INFINITY));
        ui.add_space(4.0);
        let query = self.search.trim().to_lowercase();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (i, p) in s.cfg.profiles.iter().enumerate() {
                if !p.name.to_lowercase().contains(&query) { continue; }
                let live = s.applied.as_ref().is_some_and(|id| p.presets.iter().any(|x| x.id == *id));
                let manual = if p.auto_switch { "" } else { ", вручную" };
                let detail = format!("Пресетов: {}{manual}", p.presets.len());
                if list_row(ui, i == s.profile, &p.name, &detail, live) { acts.push(Act::Select(i)); }
            }
        });
    }

    fn center_panel(&self, ui: &mut Ui, s: &State, acts: &mut Vec<Act>) {
        let Some(prof) = s.current() else {
            ui.add_space(96.0);
            ui.vertical_centered(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
                logo(ui.painter(), rect.center(), 22.0);
                ui.add_space(8.0);
                ui.heading("Пока нет ни одной игры");
                ui.label(hint("Нажмите «+ Добавить» слева и выберите игру или программу. Для неё появятся пресеты."));
            });
            return;
        };
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 34.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if icon_button(ui, Tone::QuietDanger, Icon::Trash, "Удалить").clicked() {
                acts.push(Act::Open(Dialog::DeleteProfile(prof.id.clone())));
            }
            if icon_button(ui, Tone::Quiet, Icon::Copy, "Дублировать").clicked() { acts.push(Act::Duplicate); }
            if icon_button(ui, Tone::Quiet, Icon::Pencil, "Переименовать").clicked() {
                acts.push(Act::Open(Dialog::Rename { id: prof.id.clone(), name: prof.name.clone(), auto: prof.auto_switch }));
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(&prof.name).font(head(26.0)).color(TEXT)).truncate());
            });
        });
        ui.add_space(4.0);

        card(ui, CARD, LINE, |ui| {
            let apps = apps_text(&prof.apps);
            ui.horizontal_wrapped(|ui| {
                field(ui, "Игра").on_hover_text("Цвет включается только в её окне (на том мониторе, где оно) и выключается, когда уходите в другое");
                if apps.is_empty() {
                    ui.label(RichText::new("Не выбрана").color(TEXT_SEC));
                } else {
                    ui.label(strong(apps.as_str()));
                }
                ui.add_space(4.0);
                let (tone, text) = if apps.is_empty() { (Tone::Primary, "Выбрать игру") } else { (Tone::Secondary, "Сменить") };
                if button(ui, tone, None, text).clicked() {
                    let target = Target::Profile(prof.id.clone());
                    acts.push(Act::Open(Dialog::Pick { target, query: String::new(), apps: sys::running_apps() }));
                }
                if !apps.is_empty() && !prof.auto_switch { ui.colored_label(WARM, "автовключение выключено"); }
            });
            ui.separator();
            for (text, key, bind, last) in [("Следующий пресет", &prof.cycle_hotkey, Bind::Cycle(prof.id.clone()), false),
                ("Выключить цвет", &prof.reset_hotkey, Bind::Reset(prof.id.clone()), true)] {
                ui.horizontal_wrapped(|ui| {
                    field(ui, text).on_hover_text("Нажмите кнопку, затем клавишу или кнопку мыши.\nEsc: отмена. Backspace: сбросить. Крестик: убрать");
                    bind_control(ui, s, key, bind, acts, false);
                    if last {
                        ui.add_space(12.0);
                        if button(ui, Tone::QuietDanger, Some(Icon::Trash), "Сбросить все клавиши").clicked() {
                            acts.push(Act::Open(Dialog::ClearKeys(prof.id.clone())));
                        }
                    }
                });
            }
        });

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(title("Пресеты"));
            ui.add_space(4.0);
            if button(ui, Tone::Secondary, Some(Icon::Plus), "Новый пресет").clicked() { acts.push(Act::AddPreset); }
        });
        ui.label(hint("Нажмите пресет, чтобы настроить. Общая клавиша переключает по очереди."))
            .on_hover_text("Выбранный пресет включится и при следующем заходе в игру.\nЕсли назначить одну клавишу нескольким пресетам, она переключает их по кругу.");
        let total = prof.presets.len();
        for (i, pre) in prof.presets.iter().enumerate() {
            let active = s.preset.as_deref() == Some(&pre.id);
            let live = s.applied.as_deref() == Some(&pre.id);
            let apps = apps_text(&pre.apps);
            let detail = if !active && !apps.is_empty() { format!("Программа: {apps}, {}", summary(pre)) } else { summary(pre) };
            let clicked = clickable_card(ui, &pre.id, active, |ui| {
                ui.allocate_ui_with_layout(vec2(ui.available_width(), 52.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_height(52.0);
                    let (rect, _) = ui.allocate_exact_size(vec2(88.0, 52.0), Sense::hover());
                    swatch(ui.painter(), rect, SWATCH.map(|rgb| {
                        let [r, g, b] = preview_color(rgb, pre);
                        Color32::from_rgb(r, g, b)
                    }));
                    ui.add_space(6.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        bind_control(ui, s, &pre.direct_hotkey, Bind::Direct(pre.id.clone()), acts, true);
                        ui.add_space(8.0);
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.add_space(4.0);
                                ui.spacing_mut().interact_size.y = 22.0;
                                ui.horizontal(|ui| {
                                    ui.scope(|ui| {

                                        let room = ui.available_width() - if live { 90.0 } else { 0.0 };
                                        ui.set_max_width(room.max(40.0));
                                        ui.add(egui::Label::new(title(pre.name.as_str())).truncate());
                                    });
                                    if live { badge(ui, "Активен"); }
                                });
                                ui.add(egui::Label::new(hint(detail.as_str())).truncate());
                            });
                        });
                    });
                });
                if !active { return; }
                ui.separator();
                let mut cycle = pre.include_in_cycle.unwrap_or(true);
                if toggle(ui, &mut cycle, "Участвует в «Следующий»").changed() {
                    acts.push(Act::Cycle(pre.id.clone(), cycle));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("Программа: {}", if apps.is_empty() { "как у игры" } else { &apps }));
                    ui.add_space(4.0);
                    if button(ui, Tone::Secondary, None, if apps.is_empty() { "Выбрать свою" } else { "Сменить" }).clicked() {
                        let target = Target::Preset(pre.id.clone());
                        acts.push(Act::Open(Dialog::Pick { target, query: String::new(), apps: sys::running_apps() }));
                    }
                    if !apps.is_empty() && button(ui, Tone::Quiet, None, "Убрать").clicked() {
                        acts.push(Act::SetProgram(Target::Preset(pre.id.clone()), None));
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if button(ui, Tone::Quiet, Some(Icon::Pencil), "Переименовать").clicked() {
                        acts.push(Act::Open(Dialog::RenamePreset { id: pre.id.clone(), name: pre.name.clone() }));
                    }
                    if button(ui, Tone::Quiet, Some(Icon::Copy), "Копировать в…").clicked() {
                        acts.push(Act::Open(Dialog::Copy { preset: pre.id.clone(), to: 0, mv: false }));
                    }
                    if button(ui, Tone::Quiet, Some(Icon::Export), "Экспорт").clicked() { acts.push(Act::ExportPreset(pre.id.clone())); }
                    ui.add_space(8.0);
                    if i > 0 && icon_button(ui, Tone::Quiet, Icon::Up, "Выше в списке").clicked() { acts.push(Act::Move(i, i - 1)); }
                    if i + 1 < total && icon_button(ui, Tone::Quiet, Icon::Down, "Ниже в списке").clicked() { acts.push(Act::Move(i, i + 1)); }
                    if total > 1 && icon_button(ui, Tone::QuietDanger, Icon::Trash, "Удалить").clicked() {
                        acts.push(Act::Open(Dialog::DeletePreset(pre.id.clone())));
                    }
                });
            });
            if clicked { acts.push(Act::Activate(pre.id.clone())); }
        }
    }

    fn inspector(&mut self, ui: &mut Ui, s: &mut State, acts: &mut Vec<Act>) {
        let Some(id) = s.preset.clone() else {
            ui.label(title("Цветокоррекция выключена"));
            ui.label(hint("Применены значения драйвера видеокарты.\nВыберите пресет в списке."));
            return;
        };
        let rules = target_rules(&s.cfg.profiles, &id);
        let Some(pre) = s.preset_mut(&id) else { return };
        let (mut edited, mut apply) = (false, false);
        if self.name_edit.0 != id { self.name_edit = (id.clone(), pre.name.clone()); }
        let entry = ui.add(egui::TextEdit::singleline(&mut self.name_edit.1).font(semi(17.0))
            .margin(egui::Margin::symmetric(10, 6)).desired_width(f32::INFINITY));
        if entry.changed() && !self.name_edit.1.trim().is_empty() {
            pre.name = self.name_edit.1.trim().into();
            edited = true;
        }
        if !entry.has_focus() { self.name_edit.1 = pre.name.clone(); }

        let mut temp_on = pre.temperature_enabled.unwrap_or(true);

        if !self.zoom { self.preview_view(ui, &rules, false); }

        if toggle(ui, &mut pre.use_driver_default, "Обычный цвет, без изменений").changed() {
            apply = true;
        }
        ui.separator();

        let off = pre.use_driver_default;
        let mut temp_toggled = false;
        let v = &mut pre.values;
        let sliders: [(&str, &mut Option<f64>, (f64, f64, f64), f64, &[u32]); 6] = [
            ("Цветовая температура", &mut v.temperature, (4000.0, 10000.0, 100.0), 6500.0, &[0xff9a3c, 0xf4f4f4, 0x7fb0ff]),
            ("Яркость", &mut v.brightness, (-100.0, 100.0, 1.0), 0.0, &[0x000000, 0xffffff]),
            ("Оттенок", &mut v.hue, (-30.0, 30.0, 1.0), 0.0, &[0xc2449a, 0xd04a3c, 0xc9a23a]),
            ("Контрастность", &mut v.contrast, (0.0, 200.0, 1.0), 100.0, &[0x777777, 0x777777, 0xf0f0f0]),
            ("Насыщенность", &mut v.saturation, (0.0, 200.0, 1.0), 100.0, &[0x808080, 0xe0483e]),
            ("Гамма (GDI)", &mut v.gamma, (GAMMA_MIN, GAMMA_MAX, 0.1), 1.0, &[0x222222, 0xd8d8d8]),
        ];
        for (i, (label, slot, range, neutral, colors)) in sliders.into_iter().enumerate() {
            let mut value = if off { neutral } else { slot.unwrap_or(neutral) };

            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.spacing_mut().interact_size.y = 20.0;
                let enabled = !off && (i != 0 || temp_on);
                ui.horizontal(|ui| {
                    if i == 0 {
                        temp_toggled = ui.checkbox(&mut temp_on, label).on_hover_text("Включить или выключить температуру").changed();
                    } else {
                        ui.label(label);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut text = if range.2 < 1.0 { format!("{value:.1}") } else { format!("{value:.0}") };
                        if i == 0 { text.push_str(" K"); }

                        let ink = if enabled && value != neutral { ACCENT } else { TEXT_SEC };
                        ui.label(RichText::new(text).font(head(17.0)).color(ink));
                    });
                });
                if fader(ui, &mut value, range, neutral, colors, enabled) {
                    *slot = Some(value);
                    apply = true;
                }
            });
        }
        if temp_toggled {
            pre.temperature_enabled = Some(temp_on);
            pre.use_driver_default = false;
            apply = true;
        }
        ui.add_space(4.0);
        if button(ui, Tone::Secondary, None, "Вернуть стандартные значения").clicked() {
            pre.temperature_enabled = None;
            pre.use_driver_default = false;
            pre.values = NEUTRAL;
            apply = true;
        }
        ui.label(hint("Изменения применяются и сохраняются сразу"));
        ui.separator();
        let gamma = if pre.use_driver_default { 1.0 } else { pre.values.gamma.unwrap_or(1.0) };
        ui.label(hint(format!("Гамма GDI: {gamma:.1}")));
        gamma_curve(ui, gamma);
        if apply { acts.push(Act::Activate(id)); }
        self.dirty |= edited || apply;
    }

    fn preview_view(&mut self, ui: &mut Ui, rules: &[Rule], big: bool) {
        let program = apps_text(rules);

        let area = if big { ui.available_size() - vec2(0.0, 36.0) } else { vec2(ui.available_width(), 200.0) };
        self.wanted = Some(if big { frame_limit(area * ui.ctx().pixels_per_point()) } else { [672, 420] });
        let status = self.preview.status;
        let (Some(before), Some(after), false) = (&self.preview.before, &self.preview.after, rules.is_empty()) else {
            let locked = rules.is_empty() || status == Some(Status::Closed);
            let text: String = match status {
                _ if rules.is_empty() => "Предпросмотр заблокирован\nВыберите программу для этой игры".into(),
                Some(Status::Closed) => format!("Предпросмотр заблокирован\nОткройте {program}, и кадр появится сам"),
                Some(Status::Minimized) => format!("Окно {program} свёрнуто. Разверните его, чтобы снять кадр.\n\
                    Игры в полноэкранном режиме сворачиваются при Alt+Tab: включите «в окне без рамки»"),
                Some(Status::Blank) => "Окно не отдаёт картинку. Включите в игре режим «в окне без рамки».\n\
                    Если игра запущена от администратора, запустите так же ChromaGate".into(),
                _ => "Ищу окно программы…".into(),
            };
            let height = if big { area.y } else { 180.0 };
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
            ui.painter().rect(rect, 10, BG, Stroke::new(1.0_f32, LINE), StrokeKind::Inside);
            let glyph = if locked { Icon::Lock } else { Icon::Search };
            let mut job = egui::text::LayoutJob::simple(text, regular(SMALL), TEXT_SEC, rect.width() - 28.0);
            job.halign = egui::Align::Center;
            let galley = ui.painter().layout_job(job);
            let top = rect.center().y - (galley.size().y + 26.0) / 2.0;
            icon(ui.painter(), pos2(rect.center().x, top + 8.0), glyph, TEXT_SEC);
            ui.painter().galley(pos2(rect.center().x, top + 26.0), galley, TEXT_SEC);
            return;
        };
        let full = after.size_vec2();
        let size = full * (area.x / full.x).min(area.y / full.y);
        let (slot, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.y), Sense::hover());
        let rect = Rect::from_center_size(slot.center(), size);
        let resp = ui.interact(rect, ui.id().with("frame"), Sense::click_and_drag());
        let original = resp.is_pointer_button_down_on();
        self.peek = original;
        let texture = if original { before } else { after };
        egui::Image::new((texture.id(), size)).corner_radius(2).paint_at(ui, rect);
        if original {
            let chip = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(84.0, 24.0));
            ui.painter().rect_filled(chip, 6, Color32::from_black_alpha(190));
            ui.painter().text(chip.center(), egui::Align2::CENTER_CENTER, "Оригинал", semi(SMALL), TEXT);
        }
        if !big {
            let corner = Rect::from_min_size(pos2(rect.right() - 38.0, rect.top() + 6.0), vec2(32.0, 32.0));
            let expand = ui.interact(corner, ui.id().with("expand"), Sense::click()).on_hover_text("Увеличить предпросмотр");
            let shade = if expand.hovered() || expand.has_focus() { 225 } else { 160 };
            ui.painter().rect_filled(corner, 6, Color32::from_black_alpha(shade));
            icon(ui.painter(), corner.center(), Icon::Expand, TEXT);
            if expand.clicked() {
                self.zoom = true;
                ui.ctx().request_repaint();
            }
        }
        ui.label(hint(match status {
            Some(Status::Minimized) => "Окно свёрнуто, это последний кадр",
            Some(Status::Blank) => "Новый кадр не снимается, это последний",
            _ => "Примерный вид. Зажмите мышь, чтобы увидеть оригинал",
        }));
    }

    fn zoomed_view(&mut self, ui: &mut Ui, s: &State) {
        let Some(id) = s.preset.as_deref() else { return };
        let rules = target_rules(&s.cfg.profiles, id);
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 34.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if button(ui, Tone::Secondary, Some(Icon::Close), "Свернуть (Esc)").clicked() {
                self.zoom = false;
                ui.ctx().request_repaint();
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.label(title("Предпросмотр"));
                ui.add(egui::Label::new(hint(apps_text(&rules))).truncate());
            });
        });
        ui.vertical_centered(|ui| self.preview_view(ui, &rules, true));
    }

    fn rules_tab(&mut self, ui: &mut Ui, s: &mut State, acts: &mut Vec<Act>) {
        ui.set_max_width(1080.0);
        ui.heading("Дополнительные настройки");
        ui.add_space(4.0);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {

            ui.columns(2, |columns| {
                self.program_card(&mut columns[0], s, acts);
                let ui = &mut columns[1];
                ui.label(title("Окна игр"));
                ui.label(hint("Выберите программу или задайте заголовок окна. Программа отдельного пресета важнее программы профиля."));
                if s.cfg.profiles.is_empty() { ui.label(hint("Пока нет ни одной игры")); }
                for p in &mut s.cfg.profiles {
                    card(ui, CARD, LINE, |ui| {
                        ui.label(title(p.name.as_str()));
                        self.dirty |= toggle(ui, &mut p.auto_switch, "Автопереключение").changed();
                        for rule in &p.apps {
                            ui.allocate_ui_with_layout(vec2(ui.available_width(), 32.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if icon_button(ui, Tone::QuietDanger, Icon::Close, "Убрать").clicked() {
                                    acts.push(Act::DeleteRule(p.id.clone(), rule.id.clone()));
                                }
                                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    ui.scope(|ui| {
                                        ui.set_max_width((ui.available_width() - 170.0).max(60.0));
                                        ui.add(egui::Label::new(strong(rule.pattern.as_str())).truncate());
                                    });
                                    ui.label(hint(MODES.iter().find(|m| m.0 == rule.match_mode).map_or("", |m| m.1)));
                                });
                            });
                        }
                        if button(ui, Tone::Secondary, Some(Icon::Plus), "Выбрать программу").clicked() {
                            let target = Target::AddRule(p.id.clone());
                            acts.push(Act::Open(Dialog::Pick { target, query: String::new(), apps: sys::running_apps() }));
                        }
                        ui.label(hint("Или впишите вручную"));
                        let (pattern, mode) = self.rule_edit.entry(p.id.clone()).or_default();
                        ui.horizontal_wrapped(|ui| {
                            ui.add(egui::TextEdit::singleline(pattern).margin(egui::Margin::symmetric(10, 7)).desired_width(160.0));
                            egui::ComboBox::from_id_salt(&p.id).selected_text(MODES[*mode].1).show_ui(ui, |ui| {
                                for (i, m) in MODES.iter().enumerate() { ui.selectable_value(mode, i, m.1); }
                            });
                            if button(ui, Tone::Secondary, None, "Добавить").clicked() {
                                acts.push(Act::AddRule(p.id.clone(), pattern.trim().into(), MODES[*mode].0));
                            }
                        });
                    });
                }
            });
        });
    }

    fn program_card(&mut self, ui: &mut Ui, s: &mut State, acts: &mut Vec<Act>) {
        let mut system = self.system.take()
            .filter(|c| c.at.elapsed() < Duration::from_secs(1))
            .unwrap_or_else(|| SystemInfo {
                at: Instant::now(), monitors: sys::monitors(),
                autostart: win::autostart_enabled(), unlocked: win::gamma_unlocked(),
            });
        ui.label(title("Программа"));
        card(ui, CARD, LINE, |ui| {
            ui.label(hint(format!("Окно: {}", s.window)));
            self.dirty |= toggle(ui, &mut s.cfg.reset_on_exit, "Сбрасывать цвет при выходе").changed();
            let mut tray = s.cfg.close_to_tray.unwrap_or(true);
            if toggle(ui, &mut tray, "Крестик сворачивает в трей (выход через значок у часов)").changed() {
                s.cfg.close_to_tray = Some(tray);
                self.dirty = true;
            }
            let mut auto = system.autostart;
            if toggle(ui, &mut auto, "Запускать вместе с Windows (сразу в трее)").changed() {
                if let Err(e) = win::set_autostart(auto) { s.fail(e); }
                system.autostart = win::autostart_enabled();
            }
        });
        card(ui, CARD, LINE, |ui| {
            ui.label(title("Сравнение «до и после»"));
            ui.label(hint("Пока клавиша зажата, цвет обычный. Отпустили — пресет вернулся."));
            let key = s.cfg.compare_hotkey.clone();
            ui.horizontal(|ui| bind_control(ui, s, &key, Bind::Compare, acts, false));
        });
        card(ui, CARD, LINE, |ui| {
            ui.label(title("Мониторы"));
            let monitors = &system.monitors;
            let enabled = monitors.iter().filter(|m| !s.cfg.skip_displays.contains(&m.device)).count();
            for m in monitors {
                let mut on = !s.cfg.skip_displays.contains(&m.device);

                let changed = ui.add_enabled_ui(!on || enabled > 1, |ui| toggle(ui, &mut on, &m.label).changed()).inner;
                if changed {
                    if on { s.cfg.skip_displays.retain(|d| *d != m.device); } else { s.cfg.skip_displays.push(m.device.clone()); }
                    s.reapply();
                    self.dirty = true;
                }
            }
        });
        card(ui, CARD, LINE, |ui| {
            ui.label(title("Ограничение гаммы Windows"));
            if system.unlocked {
                ui.label(hint("Снято. Если гамма всё ещё не меняется, перезагрузите ПК."));
            } else {
                ui.label(hint("Нужно, только если Windows не принимает сильную гамму. Меняет реестр, спросит права администратора, действует после перезагрузки."));
                if button(ui, Tone::Secondary, None, "Снять ограничение гаммы").clicked() { acts.push(Act::UnlockGamma); }
            }
        });
        self.system = Some(system);
    }

    fn io_tab(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        ui.set_max_width(760.0);
        ui.heading("Импорт и экспорт пресетов");
        ui.label(hint("Обменивайтесь пресетами и профилями через JSON-файлы или компактные коды CG2:..."));
        ui.add_space(8.0);
        card(ui, CARD, LINE, |ui| {
            ui.label(title("Экспорт наружу"));
            ui.horizontal_wrapped(|ui| {
                if button(ui, Tone::Secondary, Some(Icon::Export), "Экспорт профиля JSON").clicked() { acts.push(Act::ExportProfile); }
                if button(ui, Tone::Secondary, Some(Icon::Copy), "Копировать код CG2 профиля").clicked() { acts.push(Act::CopyCode); }
                if button(ui, Tone::Secondary, Some(Icon::Export), "Экспорт всего config.json").clicked() { acts.push(Act::ExportConfig); }
            });
            if button(ui, Tone::Quiet, None, "Перечитать config.json").clicked() { acts.push(Act::Reload); }
        });
        ui.add_space(8.0);
        card(ui, CARD, LINE, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(title("Импорт из файла или кода CG2:..."));
                if button(ui, Tone::Secondary, None, "Открыть .json файл").clicked() { acts.push(Act::ImportFile); }
            });
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut self.import).font(egui::FontId::monospace(13.0))
                    .margin(egui::Margin::symmetric(10, 8)).desired_rows(9).desired_width(f32::INFINITY));
            });
            if button(ui, Tone::Primary, None, "Импортировать текст").clicked() { acts.push(Act::ImportText); }
        });
    }

    fn dialogs(&mut self, ctx: &egui::Context, s: &mut State, acts: &mut Vec<Act>) {
        let Some(mut dialog) = self.dialog.take() else { return };
        let mut close = false;
        let mut browse = None;
        let frame = egui::Frame::new().fill(CARD).stroke(Stroke::new(1.0_f32, LINE_STRONG)).corner_radius(4).inner_margin(20);
        let modal = egui::Modal::new(egui::Id::new("dialog")).frame(frame).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.spacing_mut().item_spacing.y = 10.0;
            match &mut dialog {
                Dialog::Pick { target, query, apps } => {
                    ui.label(title("Запущенные программы"));
                    ui.add(egui::TextEdit::singleline(query).hint_text("Поиск")
                        .margin(egui::Margin::symmetric(10, 7)).desired_width(f32::INFINITY)).request_focus();
                    let q = query.trim().to_lowercase();
                    let shown: Vec<_> = apps.iter().filter(|a| format!("{} {}", a.0, a.1).to_lowercase().contains(&q)).collect();
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let mut chosen = shown.first().filter(|_| enter).map(|a| a.0.clone());
                    egui::ScrollArea::vertical().max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        if shown.is_empty() { ui.label(hint("Ничего не найдено")); }
                        for (n, (exe, window)) in shown.into_iter().enumerate() {

                            if list_row(ui, n == 0 && !q.is_empty(), exe, window, false) { chosen = Some(exe.clone()); }
                        }
                    });
                    ui.horizontal(|ui| {
                        if button(ui, Tone::Secondary, None, "Указать .exe в папке…").clicked() { browse = Some(target.clone()); }
                        if button(ui, Tone::Quiet, None, "Обновить список").clicked() { *apps = sys::running_apps(); }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            close |= button(ui, Tone::Quiet, None, "Отмена").clicked();
                        });
                    });
                    if let Some(exe) = chosen {
                        acts.push(Act::SetProgram(target.clone(), Some(exe)));
                        close = true;
                    }
                }
                Dialog::Rename { id, name, auto } => {
                    ui.label(title("Название профиля"));
                    ui.add(egui::TextEdit::singleline(name).margin(egui::Margin::symmetric(10, 7)).desired_width(f32::INFINITY));
                    toggle(ui, auto, "Включать при открытии программы");
                    dialog_buttons(ui, |ui| {
                        close |= button(ui, Tone::Quiet, None, "Отмена").clicked();
                        let ok = !name.trim().is_empty();
                        if ui.add_enabled_ui(ok, |ui| button(ui, Tone::Primary, None, "Сохранить").clicked()).inner {
                            if let Some(p) = s.profile_mut(id) {
                                (p.name, p.auto_switch) = (name.trim().into(), *auto);
                                self.dirty = true;
                            }
                            close = true;
                        }
                    });
                }
                Dialog::RenamePreset { id, name } => {
                    ui.label(title("Название пресета"));
                    let entry = ui.add(egui::TextEdit::singleline(name).margin(egui::Margin::symmetric(10, 7)).desired_width(f32::INFINITY));
                    let enter = entry.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    dialog_buttons(ui, |ui| {
                        close |= button(ui, Tone::Quiet, None, "Отмена").clicked();
                        let ok = !name.trim().is_empty();
                        if ui.add_enabled_ui(ok, |ui| button(ui, Tone::Primary, None, "Сохранить").clicked()).inner || (enter && ok) {
                            if let Some(p) = s.preset_mut(id) {
                                p.name = name.trim().into();
                                self.dirty = true;
                            }
                            close = true;
                        }
                    });
                }
                Dialog::Copy { preset, to, mv } => {
                    ui.label(title("Копировать пресет в профиль"));
                    egui::ComboBox::from_id_salt("copy_to").selected_text(s.cfg.profiles.get(*to).map_or("", |p| &p.name))
                        .show_ui(ui, |ui| {
                            for (i, p) in s.cfg.profiles.iter().enumerate() { ui.selectable_value(to, i, &p.name); }
                        });
                    toggle(ui, mv, "Переместить (удалить из текущего)");
                    dialog_buttons(ui, |ui| {
                        close |= button(ui, Tone::Quiet, None, "Отмена").clicked();
                        if button(ui, Tone::Primary, None, "Готово").clicked() {

                            let source = s.cfg.profiles.iter().position(|p| p.presets.iter().any(|x| x.id == *preset));
                            let found = s.preset_mut(preset).map(|p| p.clone());
                            if let (Some(source), Some(mut copy), true) = (source, found, *to < s.cfg.profiles.len()) {
                                copy.id = gen_id("preset");
                                let new_id = copy.id.clone();
                                s.cfg.profiles[*to].presets.push(copy);
                                if *mv && *to != source && s.cfg.profiles[source].presets.len() > 1 {
                                    if s.applied.as_ref() == Some(preset) { s.applied = Some(new_id); }
                                    s.cfg.profiles[source].presets.retain(|p| p.id != *preset);
                                    if source == s.profile { s.preset = s.cfg.profiles[source].presets.first().map(|p| p.id.clone()); }
                                }
                                s.say(format!("Скопировано в «{}»", s.cfg.profiles[*to].name));
                                self.dirty = true;
                            }
                            close = true;
                        }
                    });
                }
                Dialog::ClearKeys(id) => {
                    ui.label(title("Убрать все клавиши этого профиля?"));
                    dialog_buttons(ui, |ui| {
                        close |= button(ui, Tone::Quiet, None, "Отмена").clicked();
                        if button(ui, Tone::Danger, None, "Убрать").clicked() {
                            if let Some(p) = s.profile_mut(id) {
                                (p.cycle_hotkey, p.reset_hotkey) = (None, None);
                                p.presets.iter_mut().for_each(|pre| pre.direct_hotkey = None);
                                self.dirty = true;
                                s.say("Все бинды профиля сброшены");
                            }
                            close = true;
                        }
                    });
                }
                Dialog::DeleteProfile(id) => {
                    let index = s.cfg.profiles.iter().position(|p| p.id == *id);
                    let name = index.map_or("", |i| s.cfg.profiles[i].name.as_str());
                    ui.label(title(format!("Удалить «{name}»?")));
                    ui.label(hint("Вместе с игрой удалятся все её пресеты и клавиши. Отменить это нельзя."));
                    dialog_buttons(ui, |ui| {
                        close |= button(ui, Tone::Quiet, None, "Отмена").clicked();
                        if button(ui, Tone::Danger, Some(Icon::Trash), "Удалить").clicked() {
                            if let Some(i) = index { acts.extend([Act::Select(i), Act::DeleteProfile]); }
                            close = true;
                        }
                    });
                }
                Dialog::DeletePreset(id) => {
                    let name = s.cfg.profiles.iter().flat_map(|p| &p.presets).find(|p| p.id == *id).map_or("", |p| &p.name);
                    ui.label(title(format!("Удалить пресет «{name}»?")));
                    ui.label(hint("Вместе с ним удалится его клавиша. Отменить это нельзя."));
                    dialog_buttons(ui, |ui| {
                        close |= button(ui, Tone::Quiet, None, "Отмена").clicked();
                        if button(ui, Tone::Danger, Some(Icon::Trash), "Удалить").clicked() {
                            acts.push(Act::DeletePreset(id.clone()));
                            close = true;
                        }
                    });
                }
                Dialog::Error(text) => {
                    ui.label(title("Ошибка"));
                    ui.label(text.as_str());
                    dialog_buttons(ui, |ui| close |= button(ui, Tone::Primary, None, "OK").clicked());
                }
            }
        });
        if let Some(target) = browse {

            self.browse = Some(target);
        } else if !(close || modal.should_close()) {
            self.dialog = Some(dialog);
        }
    }

    fn set_program(&mut self, s: &mut State, target: Target, exe: Option<String>) {
        let rules: Vec<Rule> = exe.iter().map(|e| exe_rule(e)).collect();
        match (&target, &exe) {
            (Target::Profile(id), _) => {
                if let Some(p) = s.profile_mut(id) {
                    p.apps = rules;
                    p.auto_switch |= exe.is_some();
                }
            }
            (Target::Preset(id), _) => {
                for p in &mut s.cfg.profiles {
                    if let Some(pre) = p.presets.iter_mut().find(|x| x.id == *id) {
                        pre.apps = rules.clone();
                        p.auto_switch |= exe.is_some();
                    }
                }
            }
            (Target::AddRule(id), Some(_)) => {
                if let Some(p) = s.profile_mut(id) {
                    p.apps.extend(rules);
                    p.auto_switch = true;
                }
            }
            (Target::NewGame, Some(exe)) => {

                if let Some(index) = profile_with_exe(&s.cfg.profiles, exe) {
                    s.select_profile(index);
                    self.search.clear();
                    return s.say("Эта игра уже добавлена");
                }
                let preset = |name: &str, values| Preset {
                    id: gen_id("preset"), name: name.into(), values, include_in_cycle: Some(true), ..Default::default()
                };
                let bright = Values { brightness: Some(15.0), hue: Some(0.0), contrast: Some(120.0),
                    saturation: Some(115.0), gamma: Some(1.6), temperature: None };
                let presets = vec![preset("Обычный", NEUTRAL), preset("Яркий", bright)];
                let name = std::path::Path::new(exe).file_stem().map_or(exe.clone(), |n| n.to_string_lossy().into_owned());
                s.cfg.profiles.push(Profile {
                    id: gen_id("profile"), name, auto_switch: true,
                    cycle_hotkey: Some(Hotkey { vk: 0x77, name: "F8".into(), code: "F8".into(), mods: 0 }),
                    default_preset_id: Some(presets[0].id.clone()), apps: rules, presets,
                    ..Default::default()
                });
                s.select_profile(s.cfg.profiles.len() - 1);
                self.search.clear();
            }
            _ => return,
        }
        s.last_match = None;
        s.say(exe.map_or("Программа убрана".into(), |e| format!("Программа: {e}")));
        self.dirty = true;
    }

    fn run(&mut self, s: &mut State, act: Act) {
        match act {
            Act::Select(i) => s.select_profile(i),
            Act::Activate(id) => s.activate(&id),
            Act::Reset => s.reset(),
            Act::Capture(bind) => {
                s.capture = Some(bind);
                s.say("Нажмите клавишу (Esc: отмена, Backspace: сбросить)");
            }
            Act::ClearKey(bind) => {
                if let Some(slot) = s.hotkey_mut(&bind) { *slot = None; }
                s.say("Клавиша сброшена");
                self.dirty = true;
            }
            Act::Open(dialog) => self.dialog = Some(dialog),
            Act::SetProgram(target, exe) => self.set_program(s, target, exe),
            Act::DeleteRule(profile, rule) => {
                if let Some(p) = s.profile_mut(&profile) { p.apps.retain(|r| r.id != rule); }
                self.dirty = true;
            }
            Act::AddRule(profile, pattern, mode) => {
                if pattern.is_empty() { return; }
                if mode == "regex" {
                    if let Err(e) = regex_of(&pattern) { return self.dialog = Some(Dialog::Error(e.to_string())); }
                }
                if let Some(p) = s.profile_mut(&profile) {
                    p.apps.push(Rule { id: gen_id("app"), label: pattern.clone(), pattern, match_mode: mode.into(), enabled: true });
                }
                self.rule_edit.remove(&profile);
                self.dirty = true;
            }
            Act::Duplicate => {
                let Some(mut copy) = s.current().cloned() else { return };
                fresh_ids(&mut copy);
                copy.name += " (копия)";
                copy.apps.iter_mut().for_each(|a| a.id = gen_id("app"));
                s.cfg.profiles.push(copy);
                s.select_profile(s.cfg.profiles.len() - 1);
                self.dirty = true;
            }
            Act::DeleteProfile => {
                if s.profile < s.cfg.profiles.len() {
                    s.cfg.profiles.remove(s.profile);

                    if s.applied.clone().is_some_and(|id| s.preset_mut(&id).is_none()) { s.auto_reset(); }
                    s.select_profile(s.profile.saturating_sub(1));
                    self.dirty = true;
                }
            }
            Act::Move(..) | Act::AddPreset | Act::Cycle(..) | Act::DeletePreset(_) => {
                let index = match &act {

                    Act::DeletePreset(id) => s.cfg.profiles.iter().position(|p| p.presets.iter().any(|x| x.id == *id)),
                    _ => Some(s.profile),
                };
                let mut activate = None;
                let Some(prof) = index.and_then(|i| s.cfg.profiles.get_mut(i)) else { return };
                match act {
                    Act::Move(a, b) if a < prof.presets.len() && b < prof.presets.len() => prof.presets.swap(a, b),
                    Act::AddPreset => {
                        let pre = Preset { id: gen_id("preset"), name: format!("Пресет {}", prof.presets.len() + 1),
                            values: NEUTRAL, include_in_cycle: Some(true), ..Default::default() };
                        activate = Some(pre.id.clone());
                        prof.presets.push(pre);
                    }
                    Act::Cycle(id, on) => {
                        prof.presets.iter_mut().filter(|p| p.id == id).for_each(|p| p.include_in_cycle = Some(on));
                    }
                    Act::DeletePreset(id) if prof.presets.len() > 1 => {
                        prof.presets.retain(|p| p.id != id);
                        let first = prof.presets.first().map(|p| p.id.clone());
                        if s.applied.as_ref() == Some(&id) { activate = first.clone(); }
                        if s.preset.as_ref() == Some(&id) { s.preset = first; }
                    }
                    _ => {}
                }
                if let Some(id) = activate {
                    let open = s.preset.clone();
                    s.activate(&id);

                    if index != Some(s.profile) { s.preset = open; }
                }
                self.dirty = true;
            }
            _ => {}
        }
    }

    fn run_file(&mut self, ctx: &egui::Context, act: Act) -> Result<(), String> {
        let shared = self.shared.clone();
        let save_as = |name: &str| rfd::FileDialog::new().add_filter("JSON", &["json"]).set_file_name(name).save_file();
        match act {
            Act::UnlockGamma => {
                let result = win::unlock_gamma();
                let mut s = lock(&shared);
                match result {
                    Ok(()) => s.say("Запрос отправлен. После подтверждения перезагрузите ПК."),
                    Err(e) => s.fail(e),
                }
            }
            Act::ExportPreset(id) => {
                let data = lock(&shared).preset_mut(&id).map(|p| envelope("preset", p));
                if let (Some(data), Some(path)) = (data, save_as("preset.json")) {
                    write_json(&path, &data)?;
                    lock(&shared).say("Пресет экспортирован");
                }
            }
            Act::ExportProfile => {
                let data = lock(&shared).current().map(|p| envelope("profile", p)).ok_or("Нет ни одного профиля.")?;
                if let Some(path) = save_as("profile.json") {
                    write_json(&path, &data)?;
                    lock(&shared).say("Профиль экспортирован");
                }
            }
            Act::ExportConfig => {
                if let Some(path) = save_as("config.json") {
                    let mut s = lock(&shared);
                    write_json(&path, &s.cfg)?;
                    s.say("Сохранена вся конфигурация config.json");
                }
            }
            Act::CopyCode => {
                let mut s = lock(&shared);
                let p = s.current().ok_or("Нет ни одного профиля.")?;
                ctx.copy_text(share_code(&envelope("profile", p)));
                s.say("Код CG2 профиля скопирован в буфер обмена");
            }
            Act::ImportFile => {
                if let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
                    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
                    self.import_data(&text)?;
                }
            }
            Act::ImportText => {
                let text = self.import.clone();
                self.import_data(&text)?;
                self.import.clear();
            }
            Act::Reload => {
                let mut s = lock(&shared);
                match read_config(&s.path) {
                    Ok(cfg) => {
                        (s.cfg, s.writable, s.last_match, s.unsaved) = (cfg, true, None, None);
                        s.select_profile(0);
                        s.say("config.json перечитан");
                        if s.applied.is_some() { s.reapply(); }
                    }

                    Err(e) => {
                        let _ = std::fs::copy(&s.path, s.path.with_extension("json.bak"));
                        s.fail(format!("config.json не перечитан ({e}), настройки оставлены прежними. Копия файла: config.json.bak"));
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn import_data(&mut self, text: &str) -> Result<(), String> {
        let import = parse_import(text)?;
        let mut s = lock(&self.shared);
        match import {
            Import::Preset(_) if s.current().is_none() => {
                return Err("Сначала добавьте игру или программу, пресет импортируется в неё.".into());
            }
            Import::Preset(mut pre) => {
                pre.id = gen_id("preset");
                let index = s.profile;
                s.say(format!("Импортирован пресет «{}»", pre.name));
                s.cfg.profiles[index].presets.push(pre);
            }
            Import::Profile(mut p) => {
                fresh_ids(&mut p);
                s.say(format!("Импортирован профиль «{}»", p.name));
                let first = s.cfg.profiles.is_empty();
                s.cfg.profiles.push(p);
                if first { s.select_profile(0); }
            }
            Import::Config(cfg) => {

                let copy = backup_config(&s.path, &s.cfg).map_err(|e| format!("Импорт отменён: {e}"))?;
                s.cfg = cfg;
                s.select_profile(0);
                s.last_match = None;
                let done = format!("Конфигурация импортирована. Прежняя сохранена в {copy}");
                s.say(done.clone());

                if s.applied.is_some() { s.reapply_saying(Some(done)); }
            }
        }
        s.save();
        self.tab = Tab::Studio;
        Ok(())
    }
}

impl eframe::App for App {

    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        input.max_texture_side = input.max_texture_side.map(|side| side.min(2048));
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let shared = self.shared.clone();
        let mut guard = lock(&shared);
        let s = &mut *guard;
        let mut acts = Vec::new();
        self.preview.poll(ctx);
        if self.zoom && self.dialog.is_none() && s.capture.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.zoom = false;
        }
        let zoomed = self.zoom && s.preset.is_some();

        if ctx.input(|i| i.viewport().close_requested()) && !win::quitting() && s.cfg.close_to_tray.unwrap_or(true) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            s.save();
            win::hide_main();
        }

        if let Some(frames) = self.hide_after {
            self.hide_after = (frames > 1).then(|| frames - 1);
            if frames == 1 { win::hide_main(); } else { ctx.request_repaint(); }
        }
        let frame = |fill, margin| egui::Frame::new().fill(fill).inner_margin(margin);

        let bar = frame(PANEL, egui::Margin::symmetric(16, 0));
        egui::TopBottomPanel::top("top").exact_height(52.0).frame(bar).show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                let (mark, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                logo(ui.painter(), mark.center(), 9.0);
                ui.label(RichText::new("ChromaGate").font(head(20.0)).color(TEXT));
                ui.add_space(20.0);
                ui.spacing_mut().item_spacing.x = 2.0;
                for (which, text) in [(Tab::Studio, "Мои игры"), (Tab::Rules, "Дополнительно"), (Tab::Io, "Перенос настроек")] {
                    if tab(ui, self.tab == which, text).clicked() { self.tab = which; }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if button(ui, Tone::Secondary, Some(Icon::Power), "Выключить цвет").clicked() { acts.push(Act::Reset); }
                    if let Some(now) = on_screen(s) { badge(ui, &now); }
                });
            });
        });
        let bar = frame(PANEL, egui::Margin::symmetric(16, 5));
        egui::TopBottomPanel::bottom("status").frame(bar).show(ctx, |ui| {
            ui.spacing_mut().interact_size.y = 20.0;
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());

                let problem = match &s.unsaved {
                    Some(e) if s.error => Some(format!("{e}. {}", s.status)),
                    Some(e) => Some(e.clone()),
                    None => s.error.then(|| s.status.clone()),
                };
                ui.painter().circle_filled(dot.center(), 4.0, if problem.is_some() { DANGER } else { OK });
                if let Some(text) = problem {

                    ui.add(egui::Label::new(RichText::new(text).size(SMALL).color(DANGER)).wrap());
                    return;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(hint(format!("Окно: {}", s.window)));
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(hint(s.status.as_str())).truncate());
                    });
                });
            });
        });
        if self.tab == Tab::Studio {
            if !zoomed {
                egui::SidePanel::left("profiles").exact_width(250.0).resizable(false).frame(frame(PANEL, egui::Margin::same(12)))
                    .show(ctx, |ui| self.profiles_panel(ui, s, &mut acts));
            }
            egui::SidePanel::right("inspector").exact_width(380.0).resizable(false).frame(frame(PANEL, egui::Margin::same(14)))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.inspector(ui, s, &mut acts));
                });
        }
        egui::CentralPanel::default().frame(frame(BG, egui::Margin::same(16))).show(ctx, |ui| match self.tab {
            Tab::Studio if zoomed => self.zoomed_view(ui, s),

            Tab::Studio => {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.center_panel(ui, s, &mut acts));
            }
            Tab::Rules => self.rules_tab(ui, s, &mut acts),
            Tab::Io => self.io_tab(ui, &mut acts),
        });
        self.dialogs(ctx, s, &mut acts);

        let mut files = Vec::new();
        for act in acts {
            match act {
                Act::UnlockGamma | Act::ExportPreset(_) | Act::ExportProfile | Act::ExportConfig | Act::CopyCode
                | Act::ImportFile | Act::ImportText | Act::Reload => files.push(act),
                _ => self.run(s, act),
            }
        }

        if self.dirty && !ctx.input(|i| i.pointer.any_down()) {
            s.save();
            self.dirty = false;
        }

        let peek = std::mem::take(&mut self.peek);
        let want = self.wanted.take().zip(s.preset.clone()).and_then(|(max, id)| {

            let on_screen = s.colors_screen(&id, &win::monitor());

            if peek && on_screen && s.comparing.is_none() {
                let down = sys::keys_down();
                if let Some(vk) = [1, 2].into_iter().find(|&vk| down[vk]) { s.compare(vk as u32); }
            }
            let rules = target_rules(&s.cfg.profiles, &id);
            let pre = s.preset_mut(&id)?;
            let look = Preset { values: pre.values, use_driver_default: pre.use_driver_default || on_screen,
                temperature_enabled: pre.temperature_enabled, ..Default::default() };
            (!rules.is_empty()).then(|| Request { id: 0, rules, look, max })
        });
        self.preview.request(ctx, want);
        drop(guard);

        if let Some(target) = self.browse.take() {
            let picked = rfd::FileDialog::new().set_title("Выберите программу")
                .add_filter("Программы", &["exe"]).add_filter("Все файлы", &["*"]).pick_file();
            if let Some(name) = picked.as_ref().and_then(|p| p.file_name()) {
                let mut s = lock(&shared);
                self.set_program(&mut s, target, Some(name.to_string_lossy().into_owned()));
                ctx.request_repaint();
            }
        }
        for act in files {
            if let Err(e) = self.run_file(ctx, act) { self.dialog = Some(Dialog::Error(e)); }
            ctx.request_repaint();
        }
    }
}
