//! The map: land, arcs, pins, labels and the paper plane.

use crate::{
    pixel::{self, HOUSE, Squares},
    theme,
    tiles::{Area, Tiles},
};
use eframe::egui::{
    self, Color32, CursorIcon, Pos2, Rect, Sense, TextureHandle, TextureOptions, Ui, Vec2, pos2,
    vec2,
};
use shot_map::{
    data::{Data, Find, FindStatus, Shot, Status},
    world::{World, project},
};

/// Tiles beyond the edge, so that a small drag needs no new picture.
const SPARE: i32 = 32;
const MAX_SCALE: f32 = 300.0;
/// Seconds from the start until the first arc, and how long one arc takes.
const INTRO_WAIT: f32 = 0.4;
const INTRO_ARC: f32 = 1.0;

pub struct City {
    pub name: String,
    /// On the projected map, on the side of the date line that is nearer to home.
    pub at: Pos2,
    pub shots: Vec<usize>,
    pub status: Status,
}

fn importance(status: Status) -> u8 {
    match status {
        Status::Todo => 5,
        Status::Yes => 4,
        Status::Replied => 3,
        Status::Auto => 2,
        Status::Sent => 1,
        Status::No => 0,
    }
}

/// Groups the shots into pins. The same name far apart (Portland, Portland) is two cities.
pub fn cities(data: &Data) -> Vec<City> {
    let home = home(data);
    let mut out: Vec<City> = vec![];
    for (i, shot) in data.shots.iter().enumerate() {
        let (Some(lat), Some(lon)) = (shot.lat, shot.lon) else {
            continue;
        };
        let at = near(project(lat, lon).into(), home);
        let name = shot.city.trim();
        let same = |c: &&mut City| same_name(&c.name, name) && c.at.distance(at) < 1.0;
        if let Some(city) = out.iter_mut().find(same) {
            city.shots.push(i);
            if importance(shot.status) > importance(city.status) {
                city.status = shot.status;
            }
        } else {
            out.push(City {
                name: name.into(),
                at,
                shots: vec![i],
                status: shot.status,
            });
        }
    }
    out
}

/// Finds that share a place on the map.
pub struct Spot {
    pub name: String,
    pub at: Pos2,
    pub finds: Vec<usize>,
}

/// Skipped finds and finds without coordinates stay off the map.
pub fn spots(data: &Data) -> Vec<Spot> {
    let home = home(data);
    let mut out: Vec<Spot> = vec![];
    for (i, find) in data.finds.iter().enumerate() {
        let (Some(lat), Some(lon)) = (find.lat, find.lon) else {
            continue;
        };
        if find.status == FindStatus::Skipped {
            continue;
        }
        let at = near(project(lat, lon).into(), home);
        match out.iter_mut().find(|s| s.at.distance(at) < 0.1) {
            Some(spot) => spot.finds.push(i),
            None => {
                let name = find.city.clone().unwrap_or_else(|| find.place.clone());
                out.push(Spot {
                    name,
                    at,
                    finds: vec![i],
                });
            }
        }
    }
    out
}

/// The copy of a place that is on the same side of the date line as home.
fn near(at: Pos2, home: Pos2) -> Pos2 {
    pos2(at.x - ((at.x - home.x) / 360.0).round() * 360.0, at.y)
}

fn home(data: &Data) -> Pos2 {
    project(data.home.lat, data.home.lon).into()
}

/// What the map should show besides the places.
#[derive(Clone, Copy, Default)]
pub struct Focus<'a> {
    /// The city whose pin is highlighted.
    pub city: Option<usize>,
    pub status: Option<Status>,
    pub project: Option<&'a str>,
}

impl Focus<'_> {
    /// Whether a shot passes the status and project filters.
    pub fn passes(&self, shot: &Shot) -> bool {
        self.status.is_none_or(|s| shot.status == s)
            && self
                .project
                .is_none_or(|p| shot.projects.iter().any(|name| same_name(name, p)))
    }
}

pub fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Click {
    City(usize),
    /// A place with finds.
    Spot(usize),
    Empty,
}

/// Seconds of animation shown so far. It only moves while the window is in use.
#[derive(Default)]
pub struct Clock {
    pub intro: f32,
    /// For the twinkling sea.
    time: f32,
    leg: usize,
    leg_part: f32,
}

impl Clock {
    fn gap(count: usize) -> f32 {
        (3.0 / count.max(1) as f32).min(0.3)
    }

    /// How much of arc `i` is drawn, 0 to 1.
    fn drawn(&self, i: usize, count: usize) -> f32 {
        let start = INTRO_WAIT + i as f32 * Self::gap(count);
        let part = ((self.intro - start) / INTRO_ARC).clamp(0.0, 1.0);
        1.0 - (1.0 - part).powi(3)
    }

    pub fn intro_done(&self, count: usize) -> bool {
        self.intro >= INTRO_WAIT + INTRO_ARC + count as f32 * Self::gap(count)
    }

    pub fn finish(&mut self) {
        self.intro = f32::MAX;
    }

    /// A good moment for a picture: everything drawn, the plane on its way.
    pub fn pose(&mut self) {
        self.finish();
        self.leg_part = 0.58;
    }
}

pub struct MapView {
    world: World,
    center: Pos2,
    /// Points on screen per degree.
    scale: f32,
    goal: (Pos2, f32),
    /// Still framed on all pins, so a new size or new data frames it again.
    fitted: bool,
    ready: bool,
    size: Vec2,
    base: Option<Base>,
}

struct Base {
    area: Area,
    texture: TextureHandle,
    stars: Vec<(i32, i32)>,
}

/// Everything the map draws on top of the land.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub data: Option<&'a Data>,
    pub cities: &'a [City],
    pub spots: &'a [Spot],
    pub focus: Focus<'a>,
}

/// The tile grid on screen.
#[derive(Clone, Copy)]
struct Grid {
    origin: Pos2,
    tile: f32,
}

impl Grid {
    fn tile_at(&self, at: Pos2) -> (i32, i32) {
        let d = (at - self.origin) / self.tile;
        (d.x.floor() as i32, d.y.floor() as i32)
    }

    /// The middle of the tile that `at` is in.
    fn settle(&self, at: Pos2) -> Pos2 {
        let (x, y) = self.tile_at(at);
        self.origin + vec2(x as f32 + 0.5, y as f32 + 0.5) * self.tile
    }
}

impl MapView {
    pub fn new() -> Self {
        MapView {
            world: World::load(),
            center: Pos2::ZERO,
            scale: 1.0,
            goal: (Pos2::ZERO, 1.0),
            fitted: true,
            ready: false,
            size: Vec2::ZERO,
            base: None,
        }
    }

    pub fn is_fitted(&self) -> bool {
        self.fitted
    }

    pub fn reset(&mut self) {
        self.fitted = true;
    }

    pub fn center_on(&mut self, at: Pos2) {
        self.fitted = false;
        self.goal.0 = at;
    }

    #[cfg(debug_assertions)]
    pub fn zoom_to(&mut self, at: Pos2, scale: f32) {
        self.fitted = false;
        self.goal = (at, scale);
        (self.center, self.scale) = self.goal;
    }

    #[cfg(test)]
    pub fn on_screen(&self, at: Pos2) -> Pos2 {
        // Below the tabs.
        self.to_screen(Rect::from_min_size(pos2(0.0, 52.0), self.size), at)
    }

    fn to_screen(&self, rect: Rect, at: Pos2) -> Pos2 {
        rect.center() + (at - self.center) * self.scale
    }

    /// Home, every pin and the arcs between them, with a margin.
    fn fit(scene: &Scene, size: Vec2) -> (Pos2, f32) {
        let Some(data) = scene.data else {
            return (pos2(10.0, -25.0), (size.x / 360.0).max(size.y / 230.0));
        };
        let home = home(data);
        let mut bounds = Rect::from_center_size(home, Vec2::ZERO);
        for city in scene.cities {
            for n in 0..=16 {
                bounds.extend_with(on_arc(home, city.at, n as f32 / 16.0));
            }
        }
        for spot in scene.spots {
            bounds.extend_with(spot.at);
        }
        let bounds = Rect::from_center_size(bounds.center(), bounds.size().max(vec2(20.0, 20.0)));
        let margin = vec2(
            (size.x * 0.13).clamp(50.0, 120.0),
            (size.y * 0.13).clamp(60.0, 100.0),
        );
        let room = (size - margin * 2.0).max(vec2(50.0, 50.0));
        let scale = (room.x / bounds.width()).min(room.y / bounds.height());
        (bounds.center(), scale)
    }

    fn limit((center, scale): (Pos2, f32), size: Vec2) -> (Pos2, f32) {
        const TOP: f32 = 140.0;
        let scale = scale.clamp((size.x / 360.0).max(size.y / (2.0 * TOP)), MAX_SCALE);
        let reach = (TOP - size.y / 2.0 / scale).max(0.0);
        (pos2(center.x, center.y.clamp(-reach, reach)), scale)
    }

    /// Returns true while the view is still gliding.
    fn glide(&mut self, dt: f32, jump: bool) -> bool {
        let off = (self.goal.0 - self.center).length() * self.goal.1;
        if jump || off < 0.5 && (self.goal.1 / self.scale - 1.0).abs() < 0.002 {
            (self.center, self.scale) = self.goal;
            return false;
        }
        let part = 1.0 - (-dt * 7.0).exp();
        self.center += (self.goal.0 - self.center) * part;
        self.scale *= (self.goal.1 / self.scale).powf(part);
        true
    }

    fn gestures(&mut self, ui: &Ui, response: &egui::Response) {
        let rect = response.rect;
        if response.dragged() && response.drag_delta() != Vec2::ZERO {
            self.fitted = false;
            self.center -= response.drag_delta() / self.scale;
            self.goal = (self.center, self.scale);
        }
        let Some(pointer) = response.hover_pos() else {
            return;
        };
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
        let factor = pinch * (scroll * 0.005).exp();
        if factor != 1.0 {
            self.fitted = false;
            let under = self.center + (pointer - rect.center()) / self.scale;
            let (_, scale) = Self::limit((self.center, self.scale * factor), rect.size());
            self.goal = (under - (pointer - rect.center()) / scale, scale);
            (self.center, self.scale) = self.goal;
        }
    }

    /// The land, painted at whole tiles. The picture is kept until the zoom changes or a drag
    /// leaves it.
    fn land(&mut self, ui: &Ui, rect: Rect) -> Grid {
        let tile = pixel::unit(ui, 4.0);
        let step = tile / self.scale;
        let half = rect.size() / 2.0 / self.scale;
        let (min, max) = (self.center - half, self.center + half);
        let floor = |x: f32| (x / step).floor() as i32;
        let (left, top, right, bottom) = (
            floor(min.x) - 1,
            floor(min.y) - 1,
            floor(max.x) + 2,
            floor(max.y) + 2,
        );
        let kept = self.base.as_ref().is_some_and(|b| {
            let a = b.area;
            a.step == step
                && a.left <= left
                && a.top <= top
                && a.left + a.width as i32 >= right
                && a.top + a.height as i32 >= bottom
        });
        if !kept {
            let area = Area {
                left: left - SPARE,
                top: top - SPARE,
                width: (right - left + SPARE * 2) as usize,
                height: (bottom - top + SPARE * 2) as usize,
                step,
                states: ((self.scale - 9.0) / 10.0).clamp(0.0, 1.0),
            };
            let Tiles { image, stars } = area.draw(&self.world);
            let old = self.base.take().map(|b| b.texture);
            let texture = match old {
                Some(mut texture) => {
                    texture.set(image, TextureOptions::NEAREST);
                    texture
                }
                None => ui
                    .ctx()
                    .load_texture("land", image, TextureOptions::NEAREST),
            };
            self.base = Some(Base {
                area,
                texture,
                stars,
            });
        }
        let base = self.base.as_ref().expect("made above");
        let area = base.area;
        let at = pos2(area.left as f32 * step, area.top as f32 * step);
        let origin = pixel::snap(ui, self.to_screen(rect, at));
        let size = vec2(area.width as f32, area.height as f32) * tile;
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let place = Rect::from_min_size(origin, size);
        ui.painter_at(rect)
            .image(base.texture.id(), place, whole, Color32::WHITE);
        Grid { origin, tile }
    }

    /// A few sea tiles light up slowly, one after another.
    fn twinkle(&self, painter: &egui::Painter, grid: Grid, rect: Rect, time: f32) {
        let Some(base) = &self.base else { return };
        let mut squares = Squares::new(grid.tile);
        for &(x, y) in &base.stars {
            let phase = (x * 37 + y * 91).rem_euclid(97) as f32 / 97.0;
            let glow = ((time / 9.0 + phase) * std::f32::consts::TAU).sin();
            let (x, y) = (x - base.area.left, y - base.area.top);
            let at = grid.origin + vec2(x as f32, y as f32) * grid.tile;
            if glow > 0.6 && rect.contains(at) {
                let strength = if glow > 0.9 { 0.75 } else { 0.35 };
                squares.block(at, 0, 0, 1, 1, theme::TWINKLE.gamma_multiply(strength));
            }
        }
        squares.paint(painter);
    }

    /// Draws the map in `rect`. `dt` is 0 while the window is not in use.
    /// Returns what was clicked and whether the view or the arcs are still moving.
    pub fn show(
        &mut self,
        ui: &Ui,
        rect: Rect,
        scene: Scene,
        clock: &mut Clock,
        dt: f32,
        awake: bool,
    ) -> (Option<Click>, bool) {
        let Scene {
            data,
            cities,
            spots,
            focus,
        } = scene;
        let response = ui.interact(rect, ui.scope_id().with("map"), Sense::click_and_drag());
        self.gestures(ui, &response);
        if self.fitted {
            self.goal = Self::fit(&scene, rect.size());
        } else if !self.ready && self.goal.1 == 1.0 {
            // Sent to a pin before the first frame: there is no zoom to keep yet.
            self.goal.1 = Self::fit(&scene, rect.size()).1;
        }
        self.goal = Self::limit(self.goal, rect.size());
        let jump = !awake || !self.ready || (self.fitted && self.size != rect.size());
        self.ready = true;
        self.size = rect.size();
        let gliding = self.glide(dt, jump);

        let painter = ui.painter_at(rect);
        let grid = self.land(ui, rect);
        clock.time += dt;
        self.twinkle(&painter, grid, rect, clock.time);
        let Some(data) = data else {
            return (None, gliding);
        };

        clock.intro += dt;
        let count = cities.len();
        let u = pixel::unit(ui, 2.0);

        // Home first, then the cities, then the finds. Pins that would cover each other step
        // aside a little. Sizes are in pixel-art squares.
        let mut sizes = vec![5];
        sizes.extend(cities.iter().map(|c| if c.shots.len() > 1 { 7 } else { 5 }));
        sizes.extend(spots.iter().map(|_| 4));
        let places = std::iter::once(home(data))
            .chain(cities.iter().map(|c| c.at))
            .chain(spots.iter().map(|s| s.at));
        let mut pins: Vec<(Pos2, f32)> = places
            .zip(&sizes)
            .map(|(at, size)| (self.to_screen(rect, at), (*size as f32 + 0.5) * u))
            .collect();
        spread(&mut pins);
        for pin in &mut pins {
            pin.0 = grid.settle(pin.0);
        }
        let start = pins[0].0;

        let hovered = response.hover_pos().and_then(|p| {
            let distance = |i: &usize| pins[*i].0.distance(p);
            (1..pins.len())
                .filter(|i| distance(i) <= pins[*i].1 + 4.0)
                .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        });
        let filtered = focus.status.is_some() || focus.project.is_some();
        let lit = |i: usize| {
            focus.city.is_none_or(|c| c == i)
                && cities[i]
                    .shots
                    .iter()
                    .any(|&n| focus.passes(&data.shots[n]))
        };
        let strong = |i: usize| hovered == Some(i + 1) || focus.city == Some(i);

        // Arcs, quiet ones below.
        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by_key(|&i| (strong(i), lit(i)));
        let mut squares = Squares::new(grid.tile);
        for &i in &order {
            let part = clock.drawn(i, count);
            let (color, solid) = match (strong(i), lit(i)) {
                (true, _) => (theme::SKY, true),
                (_, true) => (theme::SKY.gamma_multiply(0.85), false),
                _ => (theme::SKY.gamma_multiply(0.2), false),
            };
            trail(
                &mut squares,
                grid,
                rect,
                start,
                pins[i + 1].0,
                part,
                color,
                solid,
            );
        }
        squares.paint(&painter);

        // Finds are hollow, and quiet while the shots are filtered.
        let mut squares = Squares::new(u);
        for (n, spot) in spots.iter().enumerate() {
            let i = count + 1 + n;
            let on = hovered == Some(i);
            let saved = spot
                .finds
                .iter()
                .any(|&f| data.finds[f].status != FindStatus::New);
            let color = match (on, saved) {
                (true, _) => theme::TEXT,
                (_, true) => theme::WARM,
                _ if filtered || focus.city.is_some() => theme::EDGE,
                _ => theme::QUIET,
            };
            squares.gem(pins[i].0, sizes[i], color, theme::INK, true);
        }

        // Pins: they arrive together with their arc.
        for &i in &order {
            let arrived = ((clock.drawn(i, count) - 0.9) / 0.1).clamp(0.0, 1.0);
            let size = (sizes[i + 1] as f32 * arrived).round() as i32;
            if size == 0 {
                continue;
            }
            let shown = focus.status.filter(|_| lit(i)).unwrap_or(cities[i].status);
            let mut color = theme::status_color(shown);
            if !lit(i) && !strong(i) {
                color = theme::SEA.lerp_to_gamma(color, 0.35);
            }
            let edge = if strong(i) { theme::TEXT } else { theme::INK };
            squares.gem(
                pins[i + 1].0,
                size + i32::from(strong(i)),
                color,
                edge,
                false,
            );
        }
        let corner = start - vec2(5.5, 6.5) * u;
        squares.sprite(pixel::snap(ui, corner), &HOUSE, pixel::house);
        squares.paint(&painter);
        for (i, city) in cities.iter().enumerate() {
            if city.shots.len() > 1 && clock.drawn(i, count) >= 1.0 {
                let text = city.shots.len().to_string();
                let galley = theme::line(ui, &text, theme::BODY, theme::INK, 40.0);
                let at = pins[i + 1].0 - galley.size() / 2.0 + vec2(0.0, -1.0);
                painter.galley(pixel::snap(ui, at), galley, theme::INK);
            }
        }

        if clock.intro_done(count) && count > 0 {
            if !lit(clock.leg % count) || clock.leg_part > 1.1 {
                clock.leg_part = 0.0;
                clock.leg = (1..=count)
                    .map(|n| clock.leg + n)
                    .find(|n| lit(n % count))
                    .unwrap_or(0);
            }
            let end = pins[clock.leg % count + 1].0;
            clock.leg_part += dt / (2.0 + start.distance(end) / 300.0);
            if lit(clock.leg % count) {
                plane(ui, &painter, start, end, clock.leg_part);
            }
        }

        // Labels: home, what is in focus, the most important places, then finds.
        let mut wanted: Vec<usize> = (0..count).collect();
        wanted.sort_by_key(|&i| {
            let city = &cities[i];
            let weight = (importance(city.status), city.shots.len());
            std::cmp::Reverse((strong(i), lit(i), weight))
        });
        let mut labels = vec![(0, data.home.city.as_str(), theme::TEXT)];
        for i in wanted {
            if clock.drawn(i, count) >= 0.95 {
                let color = if lit(i) {
                    theme::TEXT
                } else {
                    theme::QUIET.gamma_multiply(0.6)
                };
                labels.push((i + 1, cities[i].name.as_str(), color));
            }
        }
        for (n, spot) in spots.iter().enumerate() {
            if cities
                .iter()
                .any(|c| same_name(&c.name, &spot.name) && c.at.distance(spot.at) < 1.0)
            {
                continue;
            }
            labels.push((count + 1 + n, spot.name.as_str(), theme::QUIET));
        }
        let galleys: Vec<_> = labels
            .iter()
            .map(|(pin, text, color)| (*pin, theme::line(ui, text, theme::BODY, *color, 230.0)))
            .collect();
        let sizes: Vec<_> = galleys.iter().map(|(pin, g)| (*pin, g.size())).collect();
        for ((_, galley), spot) in galleys.into_iter().zip(place(&pins, &sizes, rect)) {
            let Some(spot) = spot else { continue };
            let at = pixel::snap(ui, spot.min);
            let d = pixel::unit(ui, 1.5);
            for (x, y) in [
                (-d, -d),
                (0.0, -d),
                (d, -d),
                (-d, 0.0),
                (d, 0.0),
                (-d, d),
                (0.0, d),
                (d, d),
            ] {
                let at = at + vec2(x, y);
                painter.galley_with_override_text_color(at, galley.clone(), theme::INK);
            }
            painter.galley(at, galley, theme::TEXT);
        }

        let target = |i: usize| {
            if i <= count {
                Click::City(i - 1)
            } else {
                Click::Spot(i - count - 1)
            }
        };
        let click = response
            .clicked()
            .then(|| hovered.map_or(Click::Empty, target));
        if let Some(i) = hovered {
            ui.set_cursor_icon(CursorIcon::PointingHand);
            response.on_hover_ui_at_pointer(|ui| match target(i) {
                Click::Spot(n) => {
                    let finds = &spots[n].finds;
                    let line = |f: &Find| (theme::QUIET, f.title.clone());
                    tooltip(
                        ui,
                        &spots[n].name,
                        finds.iter().map(|&f| line(&data.finds[f])),
                    );
                }
                Click::City(n) => {
                    let line = |s: &Shot| {
                        let text = format!("{}, {}", s.place, s.status.label().to_lowercase());
                        (theme::status_color(s.status), text)
                    };
                    let shots = cities[n].shots.iter().map(|&s| line(&data.shots[s]));
                    tooltip(ui, &cities[n].name, shots);
                }
                Click::Empty => {}
            });
        } else if response.dragged() {
            ui.set_cursor_icon(CursorIcon::Grabbing);
        }
        (click, gliding || !clock.intro_done(count))
    }
}

fn tooltip(ui: &mut Ui, title: &str, lines: impl ExactSizeIterator<Item = (Color32, String)>) {
    ui.set_max_width(300.0);
    ui.label(egui::RichText::new(title).font(theme::pixel(theme::BODY)));
    let more = lines.len().saturating_sub(6);
    for (color, text) in lines.take(6) {
        ui.horizontal(|ui| {
            let u = pixel::unit(ui, 2.0);
            let (rect, _) = ui.allocate_exact_size(vec2(5.0 * u, 5.0 * u), Sense::hover());
            let mut squares = Squares::new(u);
            squares.block(pixel::snap(ui, rect.min), 0, 0, 4, 4, color);
            squares.paint(ui.painter());
            ui.label(theme::clean(ui, &text, theme::TEXT, 270.0));
        });
    }
    if more > 0 {
        ui.label(theme::read(format!("and {more} more")).color(theme::QUIET));
    }
}

/// The bend of an arc: it bows upwards, like something thrown. The steeper, the straighter,
/// so that arcs to the north fan out instead of crossing.
fn control(from: Pos2, to: Pos2) -> Pos2 {
    let d = to - from;
    let up = if d.x >= 0.0 {
        vec2(d.y, -d.x)
    } else {
        vec2(-d.y, d.x)
    };
    let bend = 0.22 * (2.2 * d.x.abs() / d.length().max(1e-6)).min(1.0);
    from + d * 0.5 + up * bend
}

fn on_arc(from: Pos2, to: Pos2, t: f32) -> Pos2 {
    let c = control(from, to);
    from + (c - from) * (2.0 * t * (1.0 - t)) + (to - from) * (t * t)
}

/// The path to a city, one tile at a time, dotted unless it is in focus.
#[expect(clippy::too_many_arguments)]
fn trail(
    squares: &mut Squares,
    grid: Grid,
    rect: Rect,
    from: Pos2,
    to: Pos2,
    part: f32,
    color: Color32,
    solid: bool,
) {
    let count = (from.distance(to) / grid.tile * 2.5).clamp(1.0, 20_000.0) as usize;
    let view = rect.expand(grid.tile);
    let mut last = None;
    let mut steps = 0;
    let mut shadow = vec![];
    let mut path = vec![];
    for n in 0..=(count as f32 * part) as usize {
        let at = on_arc(from, to, n as f32 / count as f32);
        let tile = grid.tile_at(at);
        if last == Some(tile) {
            continue;
        }
        last = Some(tile);
        steps += 1;
        if view.contains(at) && (solid || steps % 3 != 0) {
            path.push(tile);
            shadow.push((tile.0, tile.1 + 1));
        }
    }
    if part > 0.0 {
        for (x, y) in shadow {
            squares.block(grid.origin, x, y, 1, 1, theme::INK.gamma_multiply(0.35));
        }
        for (x, y) in path {
            squares.block(grid.origin, x, y, 1, 1, color);
        }
    }
}

/// A paper plane, redrawn square by square for the way it is heading.
fn plane(ui: &Ui, painter: &egui::Painter, from: Pos2, to: Pos2, part: f32) {
    if !(0.0..=1.0).contains(&part) || from.distance(to) < 40.0 {
        return;
    }
    let t = part * part * (3.0 - 2.0 * part);
    let ahead = on_arc(from, to, t + 0.01) - on_arc(from, to, t - 0.01);
    // Sixteen directions, like a sprite sheet.
    let turn = std::f32::consts::TAU / 16.0;
    let forward = Vec2::angled((ahead.angle() / turn).round() * turn);
    let side = forward.rot90();
    let color = |x: i32, y: i32| {
        let p = vec2(x as f32, y as f32);
        let (x, y) = (p.dot(forward), p.dot(side));
        let wing = (-5.5..=7.5).contains(&x) && y.abs() <= (7.5 - x) * 0.48;
        let notch = x < -2.5 && y.abs() < (-2.5 - x) * 0.9;
        (wing && !notch).then_some(if y > 0.3 { theme::SKY } else { theme::TEXT })
    };
    let mut squares = Squares::new(pixel::unit(ui, 2.0));
    let at = pixel::snap(ui, on_arc(from, to, t));
    for y in -9..=9 {
        for x in -9..=9 {
            let edge = || {
                [(1, 0), (0, 1), (-1, 0), (0, -1)]
                    .iter()
                    .any(|(a, b)| color(x + a, y + b).is_some())
            };
            if let Some(color) = color(x, y).or_else(|| edge().then_some(theme::INK)) {
                squares.block(at, x, y, 1, 1, color);
            }
        }
    }
    squares.paint(painter);
}

/// Moves pins (position, radius) apart until none covers another. The first one stays put.
fn spread(pins: &mut [(Pos2, f32)]) {
    for _ in 0..40 {
        let mut moved = false;
        for a in 0..pins.len() {
            for b in a + 1..pins.len() {
                let d = pins[b].0 - pins[a].0;
                let missing = pins[a].1 + pins[b].1 + 2.0 - d.length();
                if missing <= 0.01 {
                    continue;
                }
                moved = true;
                let way = if d.length() > 0.01 {
                    d.normalized()
                } else {
                    Vec2::angled(b as f32)
                };
                if a == 0 {
                    pins[b].0 += way * missing;
                } else {
                    pins[a].0 -= way * missing / 2.0;
                    pins[b].0 += way * missing / 2.0;
                }
            }
        }
        if !moved {
            break;
        }
    }
}

/// Finds a free spot next to its pin for each label (pin, size), first come first served.
/// A label with no free spot stays hidden.
fn place(pins: &[(Pos2, f32)], labels: &[(usize, Vec2)], area: Rect) -> Vec<Option<Rect>> {
    let mut taken: Vec<Rect> = vec![];
    let area = area.shrink(4.0);
    labels
        .iter()
        .map(|&(pin, size)| {
            let (at, radius) = pins[pin];
            let gap = radius + 7.0;
            let spots = [
                pos2(at.x + gap, at.y - size.y / 2.0),
                pos2(at.x - gap - size.x, at.y - size.y / 2.0),
                pos2(at.x - size.x / 2.0, at.y - gap - size.y + 2.0),
                pos2(at.x - size.x / 2.0, at.y + gap - 2.0),
            ];
            let free = |r: &Rect| {
                area.contains_rect(*r)
                    && taken
                        .iter()
                        .all(|t| !t.intersects(r.expand2(vec2(4.0, 0.0))))
                    && pins
                        .iter()
                        .all(|(p, radius)| r.distance_to_pos(*p) >= *radius)
            };
            let spot = spots
                .map(|min| Rect::from_min_size(min, size))
                .into_iter()
                .find(free)?;
            taken.push(spot);
            Some(spot)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_step_aside() {
        let mut pins = vec![(pos2(0.0, 0.0), 7.0); 5];
        spread(&mut pins);
        assert_eq!(pins[0].0, pos2(0.0, 0.0));
        for a in 0..5 {
            for b in a + 1..5 {
                assert!(pins[a].0.distance(pins[b].0) > 13.0);
            }
        }
    }

    #[test]
    fn labels_never_overlap() {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0));
        let mut pins: Vec<_> = (0..30)
            .map(|n| (pos2((n * 71 % 390) as f32, (n * 37 % 290) as f32), 7.0))
            .collect();
        spread(&mut pins);
        let labels: Vec<_> = (0..30).map(|n| (n, vec2(70.0, 18.0))).collect();
        let spots: Vec<Rect> = place(&pins, &labels, area).into_iter().flatten().collect();
        assert!(spots.len() > 3 && spots.len() < 30);
        for (n, a) in spots.iter().enumerate() {
            assert!(spots[n + 1..].iter().all(|b| !a.intersects(*b)));
            assert!(pins.iter().all(|(p, r)| a.distance_to_pos(*p) >= *r));
        }
    }

    #[test]
    fn across_the_pacific_is_the_short_way() {
        let text = r#"{"home":{"city":"Tokyo","lat":35.7,"lon":139.7},"shots":[
            {"place":"P","city":"Portland","lat":45.5,"lon":-122.7,"status":"no"},
            {"place":"Q","city":"portland ","lat":45.6,"lon":-122.6,"status":"todo"},
            {"place":"R","city":"Portland","lat":43.7,"lon":-70.3,"status":"sent"}]}"#;
        let cities = cities(&serde_json::from_str(text).unwrap());
        assert_eq!(cities.len(), 2);
        assert!((cities[0].at.x - 237.3).abs() < 0.1);
        assert!(cities[0].shots == [0, 1] && cities[0].status == Status::Todo);
    }
}
