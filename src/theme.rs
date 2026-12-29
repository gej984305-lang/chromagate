use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui};

pub const fn hex(c: u32) -> Color32 { Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8) }
pub const BG: Color32 = hex(0x1b1b1b);
pub const PANEL: Color32 = hex(0x151515);
pub const CARD: Color32 = hex(0x232323);
pub const RAISED: Color32 = hex(0x2a2a2a);
pub const HOVER: Color32 = hex(0x353535);
pub const LINE: Color32 = hex(0x2c2c2c);
pub const LINE_STRONG: Color32 = hex(0x474747);
pub const TEXT: Color32 = hex(0xededed);
pub const TEXT_SEC: Color32 = hex(0xadadad);
pub const ACCENT: Color32 = hex(0xf2f2f2);
const ACCENT_HOVER: Color32 = hex(0xd4d4d4);
const ACCENT_INK: Color32 = hex(0x111111);
pub const ACCENT_SOFT: Color32 = hex(0x333333);
pub const OK: Color32 = hex(0x4cc38a);
pub const WARM: Color32 = hex(0xff9a3c);
pub const DANGER: Color32 = hex(0xf0746c);
const DANGER_SOFT: Color32 = hex(0x351f1d);
const CLEAR: Color32 = Color32::TRANSPARENT;

pub const BODY: f32 = 15.0;
pub const SMALL: f32 = 13.5;

pub fn regular(size: f32) -> FontId { FontId::proportional(size) }

pub fn head(size: f32) -> FontId { FontId::new(size, FontFamily::Name("head".into())) }
pub fn semi(size: f32) -> FontId { FontId::new(size, FontFamily::Name("semi".into())) }

pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut load = |name: &str, path: &str| {
        let Ok(bytes) = std::fs::read(path) else { return false };
        fonts.font_data.insert(name.into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
        true
    };
    let has_regular = load("ui", "C:\\Windows\\Fonts\\segoeui.ttf");
    let has_semi = load("semi", "C:\\Windows\\Fonts\\seguisb.ttf");
    if has_regular { fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "ui".into()); }

    let mut chain = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if has_semi { chain.insert(0, "semi".into()); }
    fonts.families.insert(FontFamily::Name("semi".into()), chain);
    let has_head = load("head", "C:\\Windows\\Fonts\\bahnschrift.ttf");
    let mut chain = fonts.families[&FontFamily::Name("semi".into())].clone();
    if has_head { chain.insert(0, "head".into()); }
    fonts.families.insert(FontFamily::Name("head".into()), chain);
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut(|s| {
        let v = &mut s.visuals;
        (v.panel_fill, v.window_fill, v.extreme_bg_color) = (BG, CARD, BG);
        v.override_text_color = None;
        v.selection.bg_fill = hex(0x505050);
        v.selection.stroke = Stroke::new(1.0_f32, TEXT);
        v.window_corner_radius = CornerRadius::same(2);
        let w = &mut v.widgets;
        w.noninteractive.fg_stroke.color = TEXT;
        w.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
        w.noninteractive.corner_radius = CornerRadius::same(2);
        for (state, fill, line) in [
            (&mut w.inactive, RAISED, LINE_STRONG),
            (&mut w.hovered, HOVER, hex(0x5e5e5e)),
            (&mut w.active, ACCENT_SOFT, ACCENT),
            (&mut w.open, HOVER, LINE_STRONG),
        ] {
            (state.weak_bg_fill, state.bg_fill) = (fill, fill);
            state.bg_stroke = Stroke::new(1.0_f32, line);
            state.fg_stroke.color = TEXT;
            state.corner_radius = CornerRadius::same(2);
            state.expansion = 0.0;
        }
        (w.inactive.bg_fill, w.hovered.bg_fill) = (LINE_STRONG, hex(0x6a6a6a));
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        s.interaction.selectable_labels = false;
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.interact_size.y = 32.0;
        s.spacing.combo_width = 190.0;
        (s.spacing.icon_width, s.spacing.icon_width_inner) = (18.0, 10.0);
        s.text_styles = [
            (egui::TextStyle::Heading, head(24.0)),
            (egui::TextStyle::Body, regular(BODY)),
            (egui::TextStyle::Button, regular(BODY)),
            (egui::TextStyle::Small, regular(SMALL)),
            (egui::TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();
    });
}

#[derive(Clone, Copy)]
pub enum Icon { Plus, Close, Up, Down, Pencil, Copy, Trash, Export, Expand, Lock, Power, Search }

pub fn icon(painter: &egui::Painter, center: Pos2, glyph: Icon, color: Color32) {
    let at = |x: f32, y: f32| center + vec2(x - 8.0, y - 8.0);
    let stroke = Stroke::new(1.5_f32, color);
    let line = |points: &[(f32, f32)]| {
        painter.add(Shape::line(points.iter().map(|&(x, y)| at(x, y)).collect(), stroke));
    };
    match glyph {
        Icon::Plus => {
            line(&[(8.0, 3.0), (8.0, 13.0)]);
            line(&[(3.0, 8.0), (13.0, 8.0)]);
        }
        Icon::Close => {
            line(&[(4.5, 4.5), (11.5, 11.5)]);
            line(&[(11.5, 4.5), (4.5, 11.5)]);
        }
        Icon::Up => {
            line(&[(8.0, 13.0), (8.0, 3.5)]);
            line(&[(4.0, 7.5), (8.0, 3.5), (12.0, 7.5)]);
        }
        Icon::Down => {
            line(&[(8.0, 3.0), (8.0, 12.5)]);
            line(&[(4.0, 8.5), (8.0, 12.5), (12.0, 8.5)]);
        }
        Icon::Pencil => {
            line(&[(3.0, 13.0), (3.6, 10.3), (10.9, 3.0), (13.0, 5.1), (5.7, 12.4), (3.0, 13.0)]);
            line(&[(9.2, 4.7), (11.3, 6.8)]);
        }
        Icon::Copy => {
            line(&[(5.5, 5.5), (13.0, 5.5), (13.0, 13.0), (5.5, 13.0), (5.5, 5.5)]);
            line(&[(3.0, 10.5), (3.0, 3.0), (10.5, 3.0)]);
        }
        Icon::Trash => {
            line(&[(3.0, 4.5), (13.0, 4.5)]);
            line(&[(6.0, 4.5), (6.0, 2.5), (10.0, 2.5), (10.0, 4.5)]);
            line(&[(4.5, 4.5), (5.0, 13.5), (11.0, 13.5), (11.5, 4.5)]);
        }
        Icon::Export => {
            line(&[(8.0, 10.0), (8.0, 2.5)]);
            line(&[(5.0, 5.5), (8.0, 2.5), (11.0, 5.5)]);
            line(&[(3.0, 9.5), (3.0, 13.5), (13.0, 13.5), (13.0, 9.5)]);
        }
        Icon::Expand => {
            line(&[(9.5, 3.0), (13.0, 3.0), (13.0, 6.5)]);
            line(&[(13.0, 3.0), (9.0, 7.0)]);
            line(&[(6.5, 13.0), (3.0, 13.0), (3.0, 9.5)]);
            line(&[(3.0, 13.0), (7.0, 9.0)]);
        }
        Icon::Lock => {
            line(&[(3.5, 7.5), (12.5, 7.5), (12.5, 13.5), (3.5, 13.5), (3.5, 7.5)]);
            line(&[(5.5, 7.5), (5.5, 5.0), (6.5, 3.0), (8.0, 2.5), (9.5, 3.0), (10.5, 5.0), (10.5, 7.5)]);
        }
        Icon::Power => {
            line(&[(8.0, 2.0), (8.0, 8.0)]);
            let arc: Vec<(f32, f32)> = (0..=20)
                .map(|i| (40.0 + i as f32 * 14.0).to_radians())
                .map(|a| (8.0 + 5.5 * a.sin(), 8.5 - 5.5 * a.cos()))
                .collect();
            line(&arc);
        }
        Icon::Search => {
            painter.circle_stroke(at(7.0, 7.0), 4.0, stroke);
            line(&[(10.0, 10.0), (13.5, 13.5)]);
        }
    }
}

pub fn logo(painter: &egui::Painter, center: Pos2, radius: f32) {
    painter.circle_filled(center, radius, hex(0x5aa2ff));
    let half = Rect::from_min_max(pos2(center.x, center.y - radius), center + vec2(radius, radius));
    painter.with_clip_rect(half).circle_filled(center, radius, WARM);
}

fn focus_ring(ui: &Ui, resp: &Response, rect: Rect, radius: u8) {
    if resp.has_focus() {
        ui.painter().rect_stroke(rect, radius, Stroke::new(1.5_f32, ACCENT), StrokeKind::Outside);
    }
}

fn elided(painter: &egui::Painter, left: Pos2, text: &str, font: FontId, color: Color32, width: f32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    let galley = painter.layout_job(job);
    painter.galley(left - vec2(0.0, galley.size().y / 2.0), galley, color);
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {

    Primary,
    Secondary,

    Quiet,

    Danger,

    QuietDanger,
}

fn draw_button(ui: &mut Ui, tone: Tone, glyph: Option<Icon>, text: &str, min_width: f32) -> Response {
    let font = if tone == Tone::Primary { semi(BODY) } else { regular(BODY) };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER);
    let glyph_width = match glyph {
        Some(_) if text.is_empty() => 16.0,
        Some(_) => 23.0,
        None => 0.0,
    };
    let padding = if text.is_empty() { 8.0 } else { 12.0 };
    let content = galley.size().x + glyph_width;
    let (rect, resp) = ui.allocate_exact_size(vec2((content + padding * 2.0).max(min_width), 32.0), Sense::click());
    let hot = resp.hovered() || resp.has_focus();
    let (fill, line, ink) = match tone {
        Tone::Primary => (if hot { ACCENT_HOVER } else { ACCENT }, CLEAR, ACCENT_INK),
        Tone::Secondary => (if hot { HOVER } else { RAISED }, LINE_STRONG, TEXT),
        Tone::Quiet => (if hot { HOVER } else { CLEAR }, CLEAR, if hot { TEXT } else { TEXT_SEC }),
        Tone::Danger => (if hot { hex(0x4a2624) } else { DANGER_SOFT }, CLEAR, DANGER),
        Tone::QuietDanger => (if hot { DANGER_SOFT } else { CLEAR }, CLEAR, if hot { DANGER } else { TEXT_SEC }),
    };
    ui.painter().rect(rect, 2, fill, Stroke::new(1.0_f32, line), StrokeKind::Inside);
    focus_ring(ui, &resp, rect, 2);
    let x = rect.center().x - content / 2.0;
    if let Some(glyph) = glyph { icon(ui.painter(), pos2(x + 8.0, rect.center().y), glyph, ink); }
    ui.painter().galley(pos2(x + glyph_width, rect.center().y - galley.size().y / 2.0), galley, ink);
    resp
}

pub fn button(ui: &mut Ui, tone: Tone, glyph: Option<Icon>, text: &str) -> Response {
    draw_button(ui, tone, glyph, text, 0.0)
}

pub fn wide_button(ui: &mut Ui, tone: Tone, glyph: Icon, text: &str) -> Response {
    let width = ui.available_width();
    draw_button(ui, tone, Some(glyph), text, width)
}

pub fn icon_button(ui: &mut Ui, tone: Tone, glyph: Icon, tip: &str) -> Response {
    draw_button(ui, tone, Some(glyph), "", 32.0).on_hover_text(tip)
}

pub fn toggle(ui: &mut Ui, on: &mut bool, text: &str) -> Response {
    let wrap = (ui.available_width() - 44.0).max(80.0);
    let galley = ui.painter().layout(text.to_owned(), regular(BODY), TEXT, wrap);
    let size = vec2(44.0 + galley.size().x, galley.size().y.max(24.0));
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    let y = if rect.height() > 24.0 { rect.top() + 11.0 } else { rect.center().y };
    let track = Rect::from_min_size(pos2(rect.left(), y - 9.0), vec2(32.0, 18.0));
    let (fill, line, knob) = if *on { (ACCENT, ACCENT, ACCENT_INK) } else { (RAISED, hex(0x6a6a6a), TEXT_SEC) };
    ui.painter().rect(track, 2, fill, Stroke::new(1.0_f32, line), StrokeKind::Inside);
    let at = pos2(egui::lerp(track.left() + 9.0..=track.right() - 9.0, t), y);
    ui.painter().rect_filled(Rect::from_center_size(at, vec2(12.0, 12.0)), 1, knob);
    focus_ring(ui, &resp, track, 2);
    ui.painter().galley(pos2(rect.left() + 44.0, rect.center().y - galley.size().y / 2.0), galley, TEXT);
    resp
}

pub fn keycap(ui: &mut Ui, key: Option<&str>, capturing: bool) -> Response {
    let (text, ink, fill, line) = match key {
        _ if capturing => (crate::i18n::t().press_key, ACCENT, ACCENT_SOFT, ACCENT),
        Some(name) => (name, TEXT, RAISED, hex(0x5a5a5a)),
        None => (crate::i18n::t().assign, TEXT_SEC, CLEAR, LINE_STRONG),
    };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), semi(SMALL), ink);
    let (rect, resp) = ui.allocate_exact_size(vec2((galley.size().x + 20.0).max(60.0), 28.0), Sense::click());
    let (fill, line) = if resp.hovered() && !capturing { (HOVER, ACCENT) } else { (fill, line) };
    ui.painter().rect(rect, 2, fill, Stroke::new(1.0_f32, line), StrokeKind::Inside);
    focus_ring(ui, &resp, rect, 2);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, ink);
    resp
}

pub fn badge(ui: &mut Ui, text: &str) {
    let room = (ui.available_width() - 28.0).clamp(20.0, 300.0);
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), semi(12.5), OK);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    let galley = ui.painter().layout_job(job);
    let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x + 28.0, 22.0), Sense::hover());
    ui.painter().circle_filled(pos2(rect.left() + 11.0, rect.center().y), 3.0, OK);
    ui.painter().galley(pos2(rect.left() + 19.0, rect.center().y - galley.size().y / 2.0), galley, OK);
}

pub fn tab(ui: &mut Ui, selected: bool, text: &str) -> Response {

    let width = ui.painter().layout_no_wrap(text.to_owned(), semi(BODY), TEXT).size().x + 24.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, ui.available_height()), Sense::click());
    let font = if selected { semi(BODY) } else { regular(BODY) };
    let ink = if selected || resp.hovered() { TEXT } else { TEXT_SEC };
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, font, ink);
    if selected {
        let line = Rect::from_min_max(pos2(rect.left() + 12.0, rect.bottom() - 2.0), pos2(rect.right() - 12.0, rect.bottom()));
        ui.painter().rect_filled(line, 0, ACCENT);
    }
    focus_ring(ui, &resp, rect.shrink2(vec2(4.0, 10.0)), 2);
    resp
}

pub fn list_row(ui: &mut Ui, selected: bool, name: &str, detail: &str, live: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if selected { ACCENT_SOFT } else if resp.hovered() { RAISED } else { CLEAR };
        ui.painter().rect_filled(rect, 2, fill);
        if selected { ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 0, ACCENT); }
        focus_ring(ui, &resp, rect, 2);
        let width = rect.width() - if live { 40.0 } else { 24.0 };
        let font = if selected { semi(BODY) } else { regular(BODY) };
        elided(ui.painter(), rect.left_top() + vec2(12.0, 16.0), name, font, TEXT, width);
        elided(ui.painter(), rect.left_top() + vec2(12.0, 34.0), detail, regular(13.0), TEXT_SEC, width);
        if live { ui.painter().circle_filled(pos2(rect.right() - 14.0, rect.center().y), 4.0, OK); }
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

pub fn card<R>(ui: &mut Ui, fill: Color32, line: Color32, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new().fill(fill).stroke(Stroke::new(1.0_f32, line)).corner_radius(3).inner_margin(12)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn clickable_card(ui: &mut Ui, salt: &str, selected: bool, add: impl FnOnce(&mut Ui)) -> bool {
    ui.scope_builder(egui::UiBuilder::new().id_salt(salt).sense(Sense::click()), |ui| {
        let resp = ui.response();
        let (fill, line) = if selected {
            (CARD, hex(0x8a8a8a))
        } else if resp.contains_pointer() || resp.has_focus() {
            (RAISED, LINE_STRONG)
        } else {
            (BG, LINE)
        };
        card(ui, fill, line, add);
    })
    .response
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .clicked()
}

pub fn swatch(painter: &egui::Painter, rect: Rect, colors: [Color32; 8]) {
    let cell = vec2(rect.width() / 4.0, rect.height() / 2.0);
    for (n, color) in colors.into_iter().enumerate() {
        let (column, row) = (n % 4, n / 4);
        let round = |corner: bool| if corner { 2 } else { 0 };
        let radius = CornerRadius {
            nw: round(column == 0 && row == 0),
            ne: round(column == 3 && row == 0),
            sw: round(column == 0 && row == 1),
            se: round(column == 3 && row == 1),
        };
        let min = rect.min + vec2(column as f32 * cell.x, row as f32 * cell.y);
        painter.rect_filled(Rect::from_min_size(min, cell), radius, color);
    }
}

pub fn fader(ui: &mut Ui, value: &mut f64, (lo, hi, step): (f64, f64, f64), neutral: f64, colors: &[u32], enabled: bool) -> bool {
    let sense = if enabled { Sense::click_and_drag() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), sense);
    let track = rect.shrink2(vec2(4.0, 9.0));
    let dim = if enabled { 1.0 } else { 0.35 };
    let x_of = |v: f64| track.left() + track.width() * ((v - lo) / (hi - lo)).clamp(0.0, 1.0) as f32;
    let tick = track.top() - 4.0..=track.bottom() + 4.0;
    ui.painter().vline(x_of(neutral), tick, Stroke::new(2.0_f32, hex(0x7a7a7a).gamma_multiply(dim)));
    let mut mesh = egui::Mesh::default();
    for (i, &c) in colors.iter().enumerate() {
        let x = track.left() + track.width() * i as f32 / (colors.len() - 1) as f32;
        let n = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(x, track.top()), hex(c).gamma_multiply(dim));
        mesh.colored_vertex(pos2(x, track.bottom()), hex(c).gamma_multiply(dim));
        if i > 0 {
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n + 1, n);
        }
    }
    ui.painter().add(mesh);
    let hot = resp.hovered() || resp.dragged() || resp.has_focus();
    let thumb = Rect::from_center_size(pos2(x_of(*value), rect.center().y), vec2(if hot { 8.0 } else { 6.0 }, 18.0));
    ui.painter().rect(thumb, 1, TEXT.gamma_multiply(dim), Stroke::new(1.0_f32, PANEL), StrokeKind::Outside);
    if !(resp.dragged() || resp.clicked()) { return false; }
    let Some(pos) = resp.interact_pointer_pos() else { return false };
    let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0) as f64;
    let new = ((lo + (t * (hi - lo) / step).round() * step) * 100.0).round() / 100.0;
    let changed = new != *value;
    *value = new;
    changed
}
