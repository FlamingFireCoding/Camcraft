//! The 3D view of the window (#2587, #9456): the picture of the cut stock and
//! of the solid machine (#9061) with the path of the tool and the tool drawn
//! over it, under the cards of `cards` and the view cube. It shows material,
//! so it has no colour that means good or bad.
//! Provenance: our own layout over egui's painter and widgets.

use egui::{Color32, ColorImage, Key, PointerButton, Rect, Role, Sense, Shape, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, WidgetInfo, pos2, vec2};

use super::{Kind, View, ink, look, weak};
use crate::playback::{Camera, Engine, Picture, Placed, Playback, Side, Steel};
use crate::viewer::Model;
use camcraft_sim::geometry::Point3;

mod cards;
mod cube;
mod path;

pub use path::pen as path_pen;
pub(super) use path::sample as path_sample;

/// The most pixels of a picture. Under it, a picture at rest has each pixel
/// of the screen. While the eye or the playhead moves, it has those that the
/// computer has time for (`Engine::quick_pixels`).
const PIXELS: f32 = 4_000_000.0;
/// How long the pane counts as moving after the last change, in seconds.
const SETTLE: f64 = 0.2;
/// The machine in full light: the spindle side, the work side, and the
/// shank and the holder. None means good or bad.
const HEAD: [u8; 3] = [0x8C, 0xC8, 0xFF];
const WORK: [u8; 3] = [0x8A, 0x84, 0x78];
const TOOL: [u8; 3] = [0xD8, 0xD8, 0xE0];
/// How much of the light of a pixel is the machine's where it stands
/// before the stock: the cut is seen through it.
const VEIL: f32 = 0.25;

#[derive(Default)]
pub(super) struct Scene {
    engine: Option<Result<Engine, String>>,
    camera: Option<Camera>,
    texture: Option<TextureHandle>,
    /// The playhead and the eye of the last frame, and when they changed.
    seen: Option<(f64, Camera)>,
    moved: f64,
    /// Whether the user turned the machine off, and the path of the tool.
    pub(super) no_machine: bool,
    pub(super) no_path: bool,
    /// The path as the last frame drew it.
    path: Option<path::Drawn>,
    /// Whether the eye goes with the part. Else it stands in the machine: the
    /// table carries the part through the view, as on the real machine.
    pub(super) hold_part: bool,
    /// Whether the next picture is fitted to the machine.
    fit_machine: bool,
}

impl Scene {
    pub(super) fn picture(&self) -> Option<&Picture> {
        self.engine.as_ref()?.as_ref().ok()?.picture()
    }

    pub(super) fn camera(&self) -> Option<Camera> {
        self.camera
    }

    /// Fit the eye to the stock again, at the next draw.
    pub(super) fn fit(&mut self) {
        self.camera = None;
    }

    /// Whether there is a box of the machine to fit: a machine that is off, or
    /// that the picture does not have, has none. The picture tells it: a pose at
    /// the playhead, asked for here, would replace the pose of the cut stock.
    pub(super) fn can_fit_machine(&self) -> bool {
        !self.no_machine && self.picture().is_none_or(|picture| picture.machine.is_some())
    }

    /// Hold the part still, or the machine: the eye keeps its place at the
    /// playhead, so the view does not jump.
    pub(super) fn turn_hold(&mut self, playback: &Playback) {
        let travel = playback.travel_at(playback.transport.at(), playback.transport.frac());
        let shift = if self.hold_part { Point3::ZERO - travel } else { travel };
        self.camera = self.camera.map(|camera| camera.beside(shift));
        self.hold_part = !self.hold_part;
    }

    /// Fit the eye to the machine and the stock, at the next draw.
    pub(super) fn fit_machine(&mut self) {
        self.fit_machine = true;
    }
}

/// What the view says of its picture, each with its colour. A card shows
/// them: a text on the picture itself does not always read.
type Notes = Vec<(Color32, String)>;

/// Why there is no playback, in full. It scrolls if it takes over half
/// of the height.
pub(super) fn refused(ui: &mut Ui, why: &str) {
    let most = 0.5 * ui.available_height();
    egui::ScrollArea::vertical().id_salt("sim-refusal").max_height(most).auto_shrink([false, true]).show(ui, |ui| {
        ui.strong("No 3D playback of this program");
        ui.label(why);
        ui.colored_label(weak(ui.visuals()), "The findings and the result below do not change.");
    });
    ui.separator();
}

/// The picture in all of `ui`, and the cards over it.
pub(super) fn show(ui: &mut Ui, path: &str, model: &mut Model, view: &mut View) {
    let Some(playback) = model.playback_mut() else { return };
    let (pane, notes) = picture(ui, playback, &mut view.scene);
    // Over the picture, so that the keyboard user sees where the keys go.
    if pane.has_focus() {
        let stroke = Stroke::new(2.0, ui.visuals().text_color());
        ui.painter().rect_stroke(pane.rect, 0.0, stroke, StrokeKind::Inside);
    }
    cards::show(ui, pane.rect, path, model, view, &notes);
}

/// The size to trace for a pane of `size` pixels of the screen, of `most`
/// pixels at the most.
fn frame_of(size: egui::Vec2, most: f32) -> (u32, u32) {
    let scale = (most / (size.x * size.y).max(1.0)).sqrt().min(1.0);
    // A size that is whole but for its last digits is that whole number.
    let side = |s: f32| (s * scale + 0.01).max(1.0) as u32;
    (side(size.x), side(size.y))
}

/// The size for a pane of `size` pixels of the screen at rest: two each way
/// for each of them where that is not over the limit, so that an edge is
/// smooth. The screen then shows the mean of the four.
fn at_rest(size: egui::Vec2) -> (u32, u32) {
    let (w, h) = frame_of(size, PIXELS);
    if (w as f32) * (h as f32) * 4.0 <= PIXELS { (2 * w, 2 * h) } else { (w, h) }
}

fn image(picture: &Picture) -> ColorImage {
    let grey = |s: &u8| match s {
        0 => Color32::TRANSPARENT,
        s => {
            let light = 40 + (u16::from(*s) * 180 / 255) as u8;
            Color32::from_rgb(light, light, light.saturating_add(8))
        }
    };
    let steel = |s: Steel| {
        let base = match s.side {
            Side::Head => HEAD,
            Side::Work => WORK,
            Side::Tool => TOOL,
        };
        let [r, g, b] = base.map(|c| (u16::from(c) * u16::from(s.light) / 255) as u8);
        Color32::from_rgb(r, g, b)
    };
    let mut pixels: Vec<Color32> = picture.shade.iter().map(grey).collect();
    for (pixel, s) in pixels.iter_mut().zip(picture.machine.iter().flatten()) {
        if let Some(s) = *s {
            *pixel = if s.before_stock { pixel.lerp_to_gamma(steel(s), VEIL) } else { steel(s) };
        }
    }
    ColorImage::new([picture.w as usize, picture.h as usize], pixels)
}

fn steer(ui: &Ui, response: &egui::Response, camera: &mut Camera) {
    // egui gives no focus on a click by itself: the arrow keys need it.
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    let drag = response.drag_delta();
    if response.dragged_by(PointerButton::Primary) && !ui.input(|i| i.modifiers.shift) {
        camera.orbit(-0.01 * f64::from(drag.x), 0.01 * f64::from(drag.y));
    } else if response.dragged() {
        camera.pan(f64::from(drag.x), f64::from(drag.y), f64::from(response.rect.height()));
    }
    if response.hovered() {
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
        camera.zoom(f64::from((0.005 * scroll).exp() * pinch));
    }
    if response.has_focus() {
        // Else egui moves the focus away on an arrow key. Tab still leaves.
        let arrows = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(response.id, arrows));
        let pressed = |key| ui.input(|i| i.key_pressed(key));
        for (key, azimuth, elevation) in [(Key::ArrowLeft, -0.1, 0.0), (Key::ArrowRight, 0.1, 0.0), (Key::ArrowUp, 0.0, 0.1), (Key::ArrowDown, 0.0, -0.1)] {
            if pressed(key) {
                camera.orbit(azimuth, elevation);
            }
        }
    }
}

fn picture(ui: &mut Ui, playback: &Playback, scene: &mut Scene) -> (egui::Response, Notes) {
    let (rect, _) = ui.allocate_exact_size(ui.available_size().max(vec2(1.0, 1.0)), Sense::hover());
    let response = ui.interact(rect, egui::Id::unique("sim-picture"), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, "3D picture of the stock"));
    let visuals = ui.visuals().clone();
    ui.painter().rect_filled(rect, 0.0, look::view_ground(&visuals));
    let mut notes = Notes::new();
    let engine = scene.engine.get_or_insert_with(|| Engine::spawn(playback));
    let (at, frac) = (playback.transport.at(), playback.transport.frac());
    if std::mem::take(&mut scene.fit_machine)
        && let Some((lo, hi)) = playback.machine_bounds(at, frac)
    {
        let travel = if scene.hold_part { Point3::ZERO } else { playback.travel_at(at, frac) };
        scene.camera = Some(Camera::fit(lo, hi, f64::from(rect.width() / rect.height())).beside(Point3::ZERO - travel));
    }
    let hold_part = scene.hold_part;
    let camera = scene.camera.get_or_insert_with(|| {
        let (lo, hi) = if hold_part { playback.view_bounds() } else { playback.still_bounds() };
        Camera::fit(lo, hi, f64::from(rect.width() / rect.height()))
    });
    steer(ui, &response, camera);
    let camera = *camera;
    let now = ui.input(|i| i.time);
    let state = (playback.transport.position(), camera);
    if scene.seen.replace(state).is_some_and(|last| last != state) {
        scene.moved = now;
    }
    let moving = playback.transport.playing() || response.dragged() || (scene.moved > 0.0 && now - scene.moved < SETTLE);
    let ppp = ui.ctx().pixels_per_point();
    let no_machine = scene.no_machine;
    let placed = |at, frac| Placed {
        machine: if no_machine { None } else { playback.machine_at(at, frac).ok() },
        travel: if hold_part { Point3::ZERO } else { playback.travel_at(at, frac) },
    };
    let driven = match engine {
        Ok(engine) => {
            let pane = rect.size() * ppp;
            let size = if moving { frame_of(pane, PIXELS.min(engine.quick_pixels() as f32)) } else { at_rest(pane) };
            engine.drive(at, frac, camera, (size, moving), placed).map(|new| (engine, new))
        }
        Err(why) => Err(why.clone()),
    };
    let (engine, new) = match driven {
        Ok(ready) => ready,
        Err(why) => {
            notes.push((ink(&visuals, Kind::Fail), "The 3D playback stopped".to_owned()));
            notes.push((visuals.text_color(), why.clone()));
            scene.engine = Some(Err(why));
            return (response, notes);
        }
    };
    if moving || engine.busy() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
    }
    let Some(picture) = engine.picture() else {
        notes.push((visuals.text_color(), "Drawing the stock...".to_owned()));
        return (response, notes);
    };
    if new {
        match &mut scene.texture {
            Some(texture) => texture.set(image(picture), TextureOptions::LINEAR),
            None => scene.texture = Some(ui.ctx().load_texture("sim-picture", image(picture), TextureOptions::LINEAR)),
        }
    }
    let shown = fitted(rect, picture, ppp);
    if let Some(texture) = &scene.texture {
        ui.painter_at(rect).image(texture.id(), shown, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    // The path is under the tool, and each is from the picture's own eye.
    let part = if scene.no_path { None } else { path::show(ui, rect, shown, playback, picture, &mut scene.path) };
    tool(ui, rect, shown, playback, picture);
    let holes = (picture.unresolved > 0).then(|| format!("{} {} could not be drawn", picture.unresolved, if picture.unresolved == 1 { "pixel" } else { "pixels" }));
    notes.extend(playback.behind(picture.at).into_iter().chain(holes).chain(part).map(|text| (visuals.text_color(), text)));
    // A machine that is not drawn at all is named in the status bar.
    if !scene.no_machine
        && picture.machine.is_none()
        && playback.machine().is_ok()
        && let Err(why) = playback.machine_at(picture.at, picture.frac)
    {
        notes.push((visuals.text_color(), format!("The machine does not pose here: {why}")));
    }
    (response, notes)
}

/// Where a picture is shown in `rect`: fitted, its aspect kept. A picture with
/// each pixel of the screen, or two each way, stands on those pixels: half a pixel beside them,
/// each would be a blend of two.
fn fitted(rect: Rect, picture: &Picture, ppp: f32) -> Rect {
    let size = vec2(picture.w as f32, picture.h as f32);
    let scale = (rect.width() / size.x).min(rect.height() / size.y);
    let (w, h) = frame_of(rect.size() * ppp, PIXELS);
    if [1, 2].iter().any(|k| (k * w, k * h) == (picture.w, picture.h)) && (w as f32 + 1.0) > rect.width() * ppp {
        let size = vec2(w as f32, h as f32);
        let corner = (rect.min.to_vec2() * ppp).round() / ppp;
        return Rect::from_min_size(corner.to_pos2(), size / ppp);
    }
    Rect::from_center_size(rect.center(), size * scale)
}

/// The tool over a picture that is shown in `shown`, from the picture's own eye.
fn tool(ui: &Ui, rect: Rect, shown: Rect, playback: &Playback, picture: &Picture) {
    let painter = ui.painter_at(rect);
    let Some(tool) = playback.tool_at(picture.at, picture.frac) else { return };
    let eye = picture.eye();
    let (w, h) = (f64::from(shown.width()), f64::from(shown.height()));
    // Dark under light, so that the lines read on any ground.
    for stroke in [Stroke::new(3.0, Color32::BLACK), Stroke::new(1.0, Color32::WHITE)] {
        for line in tool.outline(&eye) {
            let points: Option<Vec<_>> = line
                .iter()
                .map(|p| eye.project(*p, w, h).map(|(x, y)| shown.min + vec2(x as f32, y as f32)))
                .collect();
            if let Some(points) = points {
                painter.add(Shape::line(points, stroke));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cut_is_seen_through_the_machine_and_the_machine_is_solid_elsewhere() {
        let camera = Camera::fit(zero(), zero(), 1.0);
        let steel = |before_stock| Some(Steel { light: 255, side: Side::Head, before_stock });
        let picture = |machine| Picture { camera, travel: zero(), quick: false, at: 0, frac: 0.0, w: 4, h: 1, shade: vec![200, 200, 0, 0], unresolved: 0, machine };
        let bare = image(&picture(None)).pixels;
        let with = image(&picture(Some(vec![None, steel(true), steel(false), None]))).pixels;
        assert_eq!((with[0], with[3]), (bare[0], bare[3]), "no machine there");
        assert_eq!(with[2], Color32::from_rgb(HEAD[0], HEAD[1], HEAD[2]), "solid with no stock behind");
        let far = |a: Color32, b: Color32| (0..3).map(|k| u32::from(a[k].abs_diff(b[k]))).sum::<u32>();
        assert!(with[1] != bare[1] && far(with[1], bare[1]) < far(with[1], with[2]), "nearer to the stock than to the machine: {with:?}");
    }

    #[test]
    fn a_picture_at_rest_has_each_pixel_of_the_screen_and_stands_on_them() {
        let rect = Rect::from_min_size(pos2(8.3, 101.0), vec2(1000.0, 600.0));
        for ppp in [1.0_f32, 1.25, 1.5, 2.0] {
            let (w, h) = frame_of(rect.size() * ppp, PIXELS);
            assert_eq!((w, h), ((1000.0 * ppp) as u32, (600.0 * ppp) as u32));
            let k = if ppp > 1.25 { 1 } else { 2 };
            assert_eq!(at_rest(rect.size() * ppp), (k * w, k * h), "{ppp}: two each way while there is room");
            let picture = Picture { camera: Camera::fit(zero(), zero(), 1.0), travel: zero(), quick: false, at: 0, frac: 0.0, w: k * w, h: k * h, shade: Vec::new(), unresolved: 0, machine: None };
            let shown = fitted(rect, &picture, ppp);
            for (have, want) in [(shown.width() * ppp, w as f32), (shown.height() * ppp, h as f32), ((shown.left() * ppp).fract().abs().min(1.0 - (shown.left() * ppp).fract().abs()), 0.0)] {
                assert!((have - want).abs() < 0.01, "{ppp}: {have} is not {want}");
            }
        }
        // A screen with more pixels than the limit, and a picture for an eye that moves, have fewer.
        for (size, most) in [(vec2(5000.0, 3000.0), PIXELS), (vec2(1000.0, 600.0), 90_000.0)] {
            let (w, h) = frame_of(size, most);
            assert!((w * h) as f32 <= 1.01 * most && (w * h) as f32 > 0.95 * most && (w as f32 / h as f32 - 5.0 / 3.0).abs() < 0.02, "{w} x {h}");
        }
    }

    fn zero() -> camcraft_sim::geometry::Point3 {
        camcraft_sim::geometry::Point3::ZERO
    }
}
