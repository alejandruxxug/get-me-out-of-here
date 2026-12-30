//! Pixel-art building blocks: everything is made of whole squares, so nothing blurs.

use crate::theme;
use eframe::egui::{
    Color32, CursorIcon, Galley, Id, Mesh, Painter, Pos2, Rect, Response, Role, Sense, Shape, Ui,
    Vec2, WidgetInfo, pos2, vec2,
};
use std::sync::Arc;

/// About `points` on screen, as a whole number of real pixels.
pub fn unit(ui: &Ui, points: f32) -> f32 {
    let scale = ui.pixels_per_point();
    (points * scale).round().max(1.0) / scale
}

/// The nearest corner of a real pixel.
pub fn snap(ui: &Ui, at: Pos2) -> Pos2 {
    let scale = ui.pixels_per_point();
    pos2(
        (at.x * scale).round() / scale,
        (at.y * scale).round() / scale,
    )
}

/// Squares collected into one shape.
pub struct Squares {
    mesh: Mesh,
    /// Size of one square.
    pub unit: f32,
}

impl Squares {
    pub fn new(unit: f32) -> Self {
        Squares {
            mesh: Mesh::default(),
            unit,
        }
    }

    pub fn rect(&mut self, rect: Rect, color: Color32) {
        self.mesh.add_colored_rect(rect, color);
    }

    /// `w` by `h` squares, `x` and `y` squares away from `from`.
    pub fn block(&mut self, from: Pos2, x: i32, y: i32, w: i32, h: i32, color: Color32) {
        let u = self.unit;
        let min = from + vec2(x as f32 * u, y as f32 * u);
        self.rect(
            Rect::from_min_size(min, vec2(w as f32 * u, h as f32 * u)),
            color,
        );
    }

    /// Draws rows of letters; `color` says what a letter means, `None` stays clear.
    pub fn sprite(&mut self, from: Pos2, art: &[&str], color: impl Fn(char) -> Option<Color32>) {
        for (y, row) in art.iter().enumerate() {
            for (x, letter) in row.chars().enumerate() {
                if let Some(color) = color(letter) {
                    self.block(from, x as i32, y as i32, 1, 1, color);
                }
            }
        }
    }

    /// A round gem. A hollow one is only a ring.
    pub fn gem(&mut self, center: Pos2, radius: i32, color: Color32, edge: Color32, hollow: bool) {
        let from = center - Vec2::splat((radius as f32 + 0.5) * self.unit);
        let r = radius as f32;
        for y in -radius..=radius {
            for x in -radius..=radius {
                let d = ((x * x + y * y) as f32).sqrt();
                let paint = if d > r + 0.4 {
                    continue;
                } else if d > r - 0.6 {
                    edge
                } else if hollow {
                    if d > r - 1.7 { color } else { theme::PANEL }
                } else if d > r - 1.7 && x + y > 1 {
                    color.lerp_to_gamma(theme::INK, 0.25)
                } else if x + y == 1 - radius && (x - y).abs() <= 1 {
                    theme::TEXT
                } else {
                    color
                };
                self.block(from, x + radius, y + radius, 1, 1, paint);
            }
        }
    }

    /// A box with cut corners, a lit edge at the top and a dark one at the bottom.
    pub fn frame(&mut self, rect: Rect, fill: Color32, light: Color32, dark: Color32) {
        let u = self.unit;
        self.rect(rect.shrink2(vec2(u, 0.0)), theme::INK);
        self.rect(rect.shrink2(vec2(0.0, u)), theme::INK);
        let inside = rect.shrink(u);
        let edge = vec2(inside.width(), u);
        self.rect(inside, fill);
        self.rect(Rect::from_min_size(inside.min, edge), light);
        self.rect(Rect::from_min_max(inside.max - edge, inside.max), dark);
    }

    pub fn paint(self, painter: &Painter) {
        if !self.mesh.is_empty() {
            painter.add(Shape::mesh(self.mesh));
        }
    }
}

pub fn panel(ui: &Ui, rect: Rect, fill: Color32) {
    ui.painter().add(panel_shape(ui, rect, fill));
}

pub fn panel_shape(ui: &Ui, rect: Rect, fill: Color32) -> Shape {
    let mut squares = Squares::new(unit(ui, 2.0));
    let rect = Rect::from_min_max(snap(ui, rect.min), snap(ui, rect.max));
    squares.frame(
        rect,
        fill,
        fill.lerp_to_gamma(theme::EDGE, 0.8),
        theme::SHADE,
    );
    Shape::mesh(squares.mesh)
}

/// A dotted rule.
pub fn rule(ui: &Ui, from: Pos2, width: f32) {
    let mut squares = Squares::new(unit(ui, 2.0));
    let from = snap(ui, from);
    for n in 0..(width / squares.unit / 4.0) as i32 {
        squares.block(from, n * 4, 0, 2, 1, theme::RULE);
    }
    squares.paint(ui.painter());
}

pub fn text(ui: &Ui, at: Pos2, galley: Arc<Galley>, color: Color32) {
    ui.painter().galley(snap(ui, at), galley, color);
}

#[derive(Clone, Copy)]
pub struct Look {
    pub fill: Color32,
    pub text: Color32,
    pub size: f32,
    pub pad: Vec2,
}

pub const PLAIN: Look = Look {
    fill: theme::RAISED,
    text: theme::TEXT,
    size: theme::BODY,
    pad: vec2(11.0, 6.0),
};
pub const WARM: Look = Look {
    fill: theme::WARM,
    text: theme::INK,
    ..PLAIN
};

/// A chunky button. `on` keeps it pressed, for tabs and choices.
pub fn button(ui: &mut Ui, label: &str, look: Look, on: bool) -> Response {
    let galley = theme::line(ui, label, look.size, Color32::PLACEHOLDER, 400.0);
    let (id, place) = ui.allocate_space((galley.size() + look.pad * 2.0).ceil());
    button_at(ui, place, id, label, look, on)
}

pub fn button_at(ui: &Ui, place: Rect, id: Id, label: &str, look: Look, on: bool) -> Response {
    let place = Rect::from_min_size(snap(ui, place.min), place.size());
    let response = ui.interact(place, id, Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, on, label));
    let down = on || response.is_pointer_button_down_on();
    let lit = response.hovered() || response.has_focus();
    let mut fill = look.fill;
    if lit && !down {
        fill = fill.lerp_to_gamma(theme::TEXT, 0.12);
    }
    let light = fill.lerp_to_gamma(theme::TEXT, 0.35);
    let dark = fill.lerp_to_gamma(theme::INK, 0.45);
    let mut squares = Squares::new(unit(ui, 2.0));
    let u = squares.unit;
    if down {
        squares.frame(place, fill.lerp_to_gamma(theme::INK, 0.1), dark, fill);
    } else {
        squares.frame(place, fill, light, dark);
    }
    if response.has_focus() {
        for x in [0.0, place.width() - u] {
            let min = place.min + vec2(x, u * 2.0);
            let side = Rect::from_min_size(min, vec2(u, place.height() - u * 4.0));
            squares.rect(side, theme::SKY);
        }
    }
    squares.paint(ui.painter());
    let galley = theme::line(ui, label, look.size, look.text, place.width());
    let shift = if down { u } else { 0.0 };
    let at = place.center() - galley.size() / 2.0 + vec2(0.0, shift - 1.0);
    text(ui, at, galley, look.text);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Buttons in a row that wraps, one of them pressed. Returns a newly picked one.
pub fn choice<T: Copy + PartialEq>(ui: &mut Ui, now: T, options: &[(T, String)]) -> Option<T> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        for (value, label) in options {
            let on = *value == now;
            let look = if on { WARM } else { PLAIN };
            if button(ui, label, look, on).clicked() && !on {
                picked = Some(*value);
            }
        }
    });
    picked
}

/// A square to tick off.
pub fn check_box(ui: &Ui, place: Rect, id: Id, label: &str, fill: Color32, done: bool) -> Response {
    let place = Rect::from_min_size(snap(ui, place.min), place.size());
    let response = ui.interact(place, id, Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, done, label));
    let mut fill = fill;
    if response.hovered() || response.has_focus() {
        fill = fill.lerp_to_gamma(theme::TEXT, 0.25);
    }
    let light = fill.lerp_to_gamma(theme::TEXT, 0.4);
    let mut squares = Squares::new(unit(ui, 2.0));
    let u = squares.unit;
    squares.frame(place, fill, light, fill.lerp_to_gamma(theme::INK, 0.4));
    if done {
        let from = snap(ui, place.center() - vec2(3.5, 3.5) * u);
        squares.sprite(from, &CHECK, |c| (c == 'x').then_some(theme::INK));
    } else {
        squares.rect(place.shrink(u * 4.0), theme::INK.gamma_multiply(0.45));
    }
    squares.paint(ui.painter());
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub const HOUSE: [&str; 11] = [
    ".....k.....",
    "....krk....",
    "...krrrk...",
    "..krrrrrk..",
    ".krrrrrrrk.",
    "krrrrrrrrrk",
    ".kwwwwwwwk.",
    ".kwyywkkwk.",
    ".kwyywkkwk.",
    ".kwwwwkkwk.",
    ".kkkkkkkkk.",
];

pub fn house(letter: char) -> Option<Color32> {
    Some(match letter {
        'k' => theme::INK,
        'r' => theme::WARM,
        'w' => theme::TEXT,
        'y' => theme::LAMP,
        _ => return None,
    })
}

pub const CHECK: [&str; 7] = [
    ".......", "......x", ".....xx", "x...xx.", "xx.xx..", ".xxx...", "..x....",
];
