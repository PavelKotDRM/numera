use eframe::egui::*;

const BLUE: Color32 = Color32::from_rgb(75, 73, 211);
pub const MINT: Color32 = Color32::from_rgb(123, 231, 207);
pub const SOFT: Color32 = Color32::from_rgb(192, 202, 234);
pub const WHITE: Color32 = Color32::WHITE;
pub const ACTION: Color32 = Color32::from_rgb(75, 73, 211);

#[derive(Clone, Copy)]
pub struct Palette {
    pub ink: Color32,
    pub muted: Color32,
    pub paper: Color32,
    pub panel: Color32,
    pub line: Color32,
    pub accent: Color32,
    pub tint: Color32,
    pub track: Color32,
    pub result: Color32,
    pub alert: Color32,
}

const LIGHT: Palette = Palette {
    ink: Color32::from_rgb(28, 36, 64),
    muted: Color32::from_rgb(86, 100, 130),
    paper: Color32::from_rgb(246, 247, 252),
    panel: WHITE,
    line: Color32::from_rgb(218, 224, 237),
    accent: BLUE,
    tint: Color32::from_rgb(231, 233, 254),
    track: Color32::from_rgb(232, 235, 245),
    result: Color32::from_rgb(33, 40, 78),
    alert: Color32::from_rgb(167, 57, 51),
};

const DARK: Palette = Palette {
    ink: Color32::from_rgb(239, 242, 255),
    muted: Color32::from_rgb(179, 190, 218),
    paper: Color32::from_rgb(16, 20, 33),
    panel: Color32::from_rgb(29, 35, 54),
    line: Color32::from_rgb(62, 71, 99),
    accent: Color32::from_rgb(185, 183, 255),
    tint: Color32::from_rgb(51, 55, 98),
    track: Color32::from_rgb(35, 42, 63),
    result: Color32::from_rgb(38, 46, 87),
    alert: Color32::from_rgb(255, 157, 150),
};

pub fn colors(ui: &Ui) -> Palette {
    if ui.visuals().dark_mode { DARK } else { LIGHT }
}

pub fn preference(value: Option<&str>) -> ThemePreference {
    match value {
        Some("light") => ThemePreference::Light,
        Some("dark") => ThemePreference::Dark,
        _ => ThemePreference::System,
    }
}

pub fn key(value: ThemePreference) -> &'static str {
    match value {
        ThemePreference::Light => "light",
        ThemePreference::Dark => "dark",
        ThemePreference::System => "system",
    }
}

pub fn title(value: ThemePreference) -> &'static str {
    match value {
        ThemePreference::Light => crate::tr().theme_light(),
        ThemePreference::Dark => crate::tr().theme_dark(),
        ThemePreference::System => crate::tr().theme_system(),
    }
}

pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let mut family = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mut bold = family.clone();
    for (name, paths, dest) in [
        (
            "Numera Regular",
            [
                r"C:\Windows\Fonts\segoeui.ttf",
                "/System/Library/Fonts/Supplemental/Arial.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            ],
            &mut family,
        ),
        (
            "Numera Semibold",
            [
                r"C:\Windows\Fonts\seguisb.ttf",
                "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            ],
            &mut bold,
        ),
    ] {
        if let Some(data) = paths.iter().find_map(|p| std::fs::read(p).ok()) {
            fonts
                .font_data
                .insert(name.into(), FontData::from_owned(data).into());
            dest.insert(0, name.into());
        }
    }
    // Keep an installed mathematical typeface in every fallback chain.
    // Windows ships Cambria Math as the second face in the Cambria collection.
    if let Some((mut data, index)) = [
        (r"C:\Windows\Fonts\cambria.ttc", 1),
        (r"C:\Windows\Fonts\seguisym.ttf", 0),
        ("/usr/share/fonts/truetype/dejavu/DejaVuMathTeXGyre.ttf", 0),
        ("/usr/share/fonts/truetype/noto/NotoSansMath-Regular.ttf", 0),
        ("/System/Library/Fonts/Supplemental/STIXGeneral.otf", 0),
    ]
    .into_iter()
    .find_map(|(path, i)| {
        std::fs::read(path)
            .ok()
            .map(|bytes| (FontData::from_owned(bytes), i))
    }) {
        data.index = index;
        let key = "Numera Symbols";
        fonts.font_data.insert(key.into(), data.into());
        family.push(key.into());
        bold.push(key.into());
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .push(key.into());
    }
    for (name, paths) in [
        (
            "math",
            [
                r"C:\Windows\Fonts\cambria.ttc",
                r"C:\Windows\Fonts\times.ttf",
                "/System/Library/Fonts/Supplemental/Times New Roman.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf",
            ],
        ),
        (
            "math_italic",
            [
                r"C:\Windows\Fonts\cambriai.ttf",
                r"C:\Windows\Fonts\timesi.ttf",
                "/System/Library/Fonts/Supplemental/Times New Roman Italic.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Italic.ttf",
            ],
        ),
    ] {
        let mut math = family.clone();
        if let Some(data) = paths.iter().find_map(|p| std::fs::read(p).ok()) {
            fonts
                .font_data
                .insert(name.into(), FontData::from_owned(data).into());
            math.insert(0, name.into());
        }
        fonts.families.insert(FontFamily::Name(name.into()), math);
    }
    fonts.families.insert(FontFamily::Proportional, family);
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), bold);
    ctx.set_fonts(fonts);
    for (theme, p) in [(Theme::Light, LIGHT), (Theme::Dark, DARK)] {
        ctx.style_mut_of(theme, |s| {
            s.spacing.item_spacing = vec2(10.0, 7.0);
            s.spacing.button_padding = vec2(12.0, 6.0);
            s.spacing.interact_size.y = 34.0;
            s.spacing.combo_height = 330.0;
            s.text_styles
                .insert(TextStyle::Body, FontId::proportional(16.0));
            s.text_styles
                .insert(TextStyle::Button, FontId::proportional(15.0));
            s.text_styles
                .insert(TextStyle::Small, FontId::proportional(13.0));
            s.visuals = theme.default_visuals();
            let v = &mut s.visuals;
            v.panel_fill = p.paper;
            v.window_fill = p.panel;
            v.window_stroke = Stroke::new(1.0, p.line);
            v.selection.bg_fill = p.tint;
            v.selection.stroke = Stroke::new(1.0, p.accent);
            v.extreme_bg_color = p.paper;
            v.text_edit_bg_color = Some(p.paper);
            v.weak_text_color = Some(p.muted);
            v.hyperlink_color = p.accent;
            v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.ink);
            for (t, bg, outline) in [
                (&mut v.widgets.inactive, p.paper, p.line),
                (&mut v.widgets.hovered, p.tint, p.accent),
                (&mut v.widgets.active, p.tint, p.accent),
                (&mut v.widgets.open, p.tint, p.accent),
            ] {
                t.fg_stroke = Stroke::new(1.2, p.ink);
                t.bg_fill = bg;
                t.weak_bg_fill = bg;
                t.bg_stroke = Stroke::new(1.0, outline);
                t.corner_radius = CornerRadius::same(8);
                t.expansion = 0.0;
            }
        });
    }
}

pub fn text(s: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(s).size(size).color(color)
}

pub fn bold(s: impl Into<String>, size: f32, color: Color32) -> RichText {
    text(s, size, color).family(FontFamily::Name("semibold".into()))
}

pub fn surface(p: Palette, fill: Color32) -> Frame {
    Frame::new()
        .fill(fill)
        .corner_radius(18)
        .stroke(Stroke::new(
            1.0,
            if fill == p.result { p.result } else { p.line },
        ))
        .inner_margin(Margin::symmetric(24, 18))
}

pub fn copy_icon() -> Atom<'static> {
    Atom::paint(Vec2::splat(16.), |ui, a| {
        let stroke = Stroke::new(1.3, SOFT);
        let p = a.rect.left_top();
        let rect = Rect::from_min_size(p + vec2(5., 5.), vec2(10., 10.));
        ui.painter()
            .rect_stroke(rect, 2, stroke, StrokeKind::Inside);
        ui.painter().add(Shape::line(
            vec![
                p + vec2(2., 11.),
                p + vec2(1., 10.),
                p + vec2(1., 2.),
                p + vec2(2., 1.),
                p + vec2(10., 1.),
                p + vec2(11., 2.),
            ],
            stroke,
        ));
    })
}

pub fn globe_icon() -> Atom<'static> {
    Atom::paint(Vec2::splat(16.), |ui, a| {
        let stroke = Stroke::new(1.2, colors(ui).muted);
        let center = a.rect.center();
        ui.painter().circle_stroke(center, 7., stroke);
        ui.painter()
            .add(epaint::EllipseShape::stroke(center, vec2(3.2, 7.), stroke));
        ui.painter()
            .hline(center.x - 7. ..=center.x + 7., center.y, stroke);
    })
}

fn label_width(ui: &Ui, s: &str, size: f32) -> f32 {
    let font = FontId::new(size, FontFamily::Name("semibold".into()));
    ui.painter()
        .layout_no_wrap(s.to_owned(), font, WHITE)
        .size()
        .x
        .ceil()
}

// A button's minimum width is not an upper bound. In particular, DejaVu
// Sans Bold needs more room for notation labels than Segoe UI. Keep the
// normal metrics where they fit, compact the padding before shrinking type,
// and wrap as a last resort. An oversized column widens both egui columns.
fn segment_metrics<T>(ui: &Ui, choices: &[(T, &str)], min_width: f32) -> (f32, f32, f32) {
    let n = choices.len() as f32;
    let available = ui.available_width() - 8. - 3. * (n - 1.) - 1.;
    let padding = ui.spacing().button_padding.x;
    for (width, pad, size) in [
        (min_width, padding, 15.),
        (0., 3., 15.),
        (0., 3., 14.),
        (0., 2., 13.),
    ] {
        let total: f32 = choices
            .iter()
            .map(|(_, label)| (label_width(ui, label, size) + 2. * pad).max(width))
            .sum();
        if total <= available {
            return (width, pad, size);
        }
    }
    (0., 2., 13.)
}

pub fn segment<T: Copy + PartialEq>(
    ui: &mut Ui,
    current: &mut T,
    choices: &[(T, &str)],
    width: f32,
) -> bool {
    let p = colors(ui);
    let mut changed = false;
    let (width, padding, size) = segment_metrics(ui, choices, width);
    Frame::new()
        .fill(p.track)
        .corner_radius(12)
        .inner_margin(4)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                ui.spacing_mut().button_padding.x = padding;
                let rtl = ui.layout().prefer_right_to_left();
                for i in 0..choices.len() {
                    let (value, label) = choices[if rtl { choices.len() - 1 - i } else { i }];
                    let active = *current == value;
                    let dark = ui.visuals().dark_mode;
                    let selected_bg = if dark {
                        Color32::from_rgb(70, 73, 137)
                    } else {
                        p.panel
                    };
                    let selected_fg = if dark { WHITE } else { p.accent };
                    let b = Button::new(bold(
                        label,
                        size,
                        if active { selected_fg } else { p.muted },
                    ))
                    .min_size(vec2(width, 34.))
                    .fill(if active {
                        selected_bg
                    } else {
                        Color32::TRANSPARENT
                    })
                    .stroke(Stroke::NONE)
                    .corner_radius(9);
                    if ui
                        .add(b)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                        && !active
                    {
                        *current = value;
                        changed = true;
                    }
                }
            });
        });
    changed
}

pub fn link(ui: &mut Ui, s: &str) -> bool {
    ui.add(Button::new(bold(s, 14., colors(ui).accent)).frame(false))
        .on_hover_cursor(CursorIcon::PointingHand)
        .clicked()
}

pub fn logo(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(38., 38.), Sense::hover());
    let paint = ui.painter();
    paint.rect_filled(r, 11, BLUE);
    let p = |x, y| r.min + vec2(x, y);
    paint.add(Shape::line(
        vec![p(10., 28.), p(10., 10.), p(27., 28.), p(27., 16.)],
        Stroke::new(3.2, Color32::WHITE),
    ));
    paint.circle_filled(p(27., 9.5), 3.1, MINT);
}

pub fn icon() -> IconData {
    IconData {
        rgba: super::icon::rgba(64),
        width: 64,
        height: 64,
    }
}
