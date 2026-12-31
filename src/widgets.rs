//! Visual style and custom UI components.

use eframe::egui::{
    self, Align2, Color32, FontId, Response, Role, Sense, Stroke, StrokeKind, TextStyle, Ui,
    WidgetInfo, vec2,
};

pub const ACCENT: Color32 = Color32::from_rgb(37, 99, 235);
pub const DANGER: Color32 = Color32::from_rgb(200, 45, 45);

/// Tunes typography and spacing while following the system light or dark theme.
pub fn apply_style(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = vec2(10.0, 8.0);
        style.spacing.button_padding = vec2(12.0, 6.0);
        style.spacing.interact_size.y = 24.0;
        for (text_style, size) in [
            (TextStyle::Heading, 22.0),
            (TextStyle::Body, 14.5),
            (TextStyle::Button, 14.5),
            (TextStyle::Small, 11.5),
            (TextStyle::Monospace, 12.0),
        ] {
            if let Some(font) = style.text_styles.get_mut(&text_style) {
                font.size = size;
            }
        }
        for widget in [
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
        ] {
            widget.corner_radius = 8.into();
        }
        style.visuals.selection.bg_fill = ACCENT;
        style.visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    });
}

/// Filled button for the primary (or destructive) action of a view.
pub fn filled_button(ui: &mut Ui, text: &str, fill: Color32) -> Response {
    let text = egui::RichText::new(text).color(Color32::WHITE).strong();
    ui.add(egui::Button::new(text).fill(fill))
}

/// On/off switch; `label` is what screen readers announce.
pub fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(40.0, 22.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), *on, label));

    let progress = ui.ctx().animate_bool_responsive(response.id, *on);
    let radius = rect.height() / 2.0;
    let off = ui.visuals().widgets.noninteractive.bg_stroke.color;
    let outline = if response.has_focus() || response.hovered() {
        Stroke::new(2.0, ui.visuals().strong_text_color())
    } else {
        Stroke::NONE
    };
    let fill = off.lerp_to_gamma(ACCENT, progress);
    ui.painter()
        .rect(rect, radius, fill, outline, StrokeKind::Outside);
    let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), progress);
    ui.painter()
        .circle_filled(egui::pos2(x, rect.center().y), radius - 3.0, Color32::WHITE);
    response
}

/// Circle with the program's initial, colored consistently by its name.
pub fn avatar(ui: &mut Ui, name: &str) {
    const COLORS: [Color32; 6] = [
        Color32::from_rgb(79, 70, 229),
        Color32::from_rgb(13, 128, 118),
        Color32::from_rgb(180, 83, 9),
        Color32::from_rgb(190, 24, 93),
        Color32::from_rgb(3, 105, 161),
        Color32::from_rgb(109, 40, 217),
    ];
    let (rect, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
    let hash = name.bytes().map(usize::from).sum::<usize>();
    ui.painter()
        .circle_filled(rect.center(), 18.0, COLORS[hash % COLORS.len()]);
    let initial: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        initial,
        FontId::proportional(17.0),
        Color32::WHITE,
    );
}
