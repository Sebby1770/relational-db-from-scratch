use crate::{
    camera::Camera,
    cli::Options,
    integrator::{Settings, ViewMode},
    render::{Frame, SAMPLE_LIMIT},
    scene::{Preset, Scene},
    write_png,
};
use font8x8::{BASIC_FONTS, UnicodeFonts};
use glam::Vec2;
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
use std::{
    error::Error,
    path::PathBuf,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

const PANEL: usize = 312;
const TOP: usize = 72;
const BOTTOM: usize = 42;
const BG: u32 = 0x10151e;
const PANEL_BG: u32 = 0x171f2b;
const TEXT: u32 = 0xe7edf5;
const MUTED: u32 = 0x94a4ba;
const ACCENT: u32 = 0xffbc75;

#[derive(Clone, Copy)]
enum Action {
    Scene(Preset),
    Bounces(i8),
    Exposure(f32),
    Aperture,
    Bvh,
    Mode,
    Experiment,
    Animate,
    Save,
}

struct Button {
    x: usize,
    y: usize,
    width: usize,
    label: String,
    action: Action,
    selected: bool,
}

impl Button {
    fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x as f32
            && x < (self.x + self.width) as f32
            && y >= self.y as f32
            && y < (self.y + 32) as f32
    }
}

struct Experiment {
    title: &'static str,
    scene: Preset,
    mode: ViewMode,
    text: &'static str,
}

const EXPERIMENTS: [Experiment; 4] = [
    Experiment {
        title: "FRESNEL / EDGE OF GLASS",
        scene: Preset::Gallery,
        mode: ViewMode::Beauty,
        text: "Orbit the large glass sphere. Compare its transparent center with its reflective rim. Why does the viewing angle change the split? Try one bounce, then eight.",
    },
    Experiment {
        title: "LIGHT CARRIES COLOR",
        scene: Preset::Cornell,
        mode: ViewMode::Beauty,
        text: "Set bounces to one, then eight. Watch the pale box beside the red wall. Which paths can carry red light onto it? Wait for the noise to settle before comparing.",
    },
    Experiment {
        title: "THE COST OF A RAY",
        scene: Preset::Lattice,
        mode: ViewMode::Cost,
        text: "Switch BVH on and off. The heatmap counts primary-ray primitive tests: blue is cheap, red is 64+. Compare tests per ray. Return to Beauty to compare the same image.",
    },
    Experiment {
        title: "A CAMERA IS A LENS",
        scene: Preset::Gallery,
        mode: ViewMode::Beauty,
        text: "Enable the lens. Right-click the small foreground spheres, then the ring. Which surfaces become sharp? Why do rays from different lens positions meet at one depth?",
    },
];

struct Viewer {
    scene: Scene,
    camera: Camera,
    settings: Settings,
    animate: bool,
    light_angle: f32,
    max_width: usize,
    pointer: Option<(f32, f32)>,
    right_down: bool,
    left_down: bool,
    experiment: usize,
    selected: String,
    message: String,
}

impl Viewer {
    fn new(options: Options) -> Self {
        Self {
            camera: Camera::for_scene(options.preset),
            scene: Scene::new(options.preset),
            settings: options.settings,
            animate: false,
            light_angle: 2.43,
            max_width: 720,
            pointer: None,
            right_down: false,
            left_down: false,
            experiment: 0,
            selected: "RIGHT-CLICK A SURFACE TO INSPECT".into(),
            message: String::new(),
        }
    }

    fn set_scene(&mut self, preset: Preset) {
        self.scene = Scene::new(preset);
        self.camera = Camera::for_scene(preset);
        self.animate = false;
        self.light_angle = 2.43;
        self.pointer = None;
        self.selected = "RIGHT-CLICK A SURFACE TO INSPECT".into();
        self.message.clear();
    }

    fn action(&mut self, action: Action, frame: &mut Frame) {
        match action {
            Action::Scene(preset) => self.set_scene(preset),
            Action::Bounces(delta) => {
                self.settings.bounces = (self.settings.bounces as i8 + delta).clamp(1, 24) as u8
            }
            Action::Exposure(delta) => {
                self.settings.exposure = (self.settings.exposure + delta).clamp(-6.0, 6.0);
                frame.develop(&self.settings);
                return;
            }
            Action::Aperture => {
                self.settings.aperture = if self.settings.aperture < 0.01 {
                    0.06
                } else if self.settings.aperture < 0.1 {
                    0.15
                } else {
                    0.0
                };
            }
            Action::Bvh => self.settings.accelerated = !self.settings.accelerated,
            Action::Mode => {
                let index = ViewMode::ALL
                    .iter()
                    .position(|m| *m == self.settings.mode)
                    .unwrap();
                self.settings.mode = ViewMode::ALL[(index + 1) % ViewMode::ALL.len()];
            }
            Action::Experiment => {
                self.experiment = (self.experiment + 1) % EXPERIMENTS.len();
                let experiment = &EXPERIMENTS[self.experiment];
                self.set_scene(experiment.scene);
                self.settings.mode = experiment.mode;
                self.settings.bounces = 8;
                self.settings.aperture = if self.experiment == 3 { 0.15 } else { 0.0 };
                self.settings.accelerated = true;
                self.settings.exposure = 0.0;
            }
            Action::Animate => {
                self.animate = !self.animate;
                return;
            }
            Action::Save => {
                let stamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis();
                let path = PathBuf::from(format!("meridian-{stamp}.png"));
                self.message = match write_png(frame, &path) {
                    Ok(()) => format!("SAVED {}", path.display()),
                    Err(error) => format!("SAVE FAILED: {error}"),
                };
                return;
            }
        }
        frame.restart();
    }

    fn buttons(&self, width: usize) -> Vec<Button> {
        let x = width - PANEL + 20;
        let mut buttons = Vec::new();
        for (i, preset) in Preset::ALL.into_iter().enumerate() {
            let name = ["GLASS ATELIER", "CORNELL CHAMBER", "ORBITAL LATTICE"][i];
            buttons.push(Button {
                x,
                y: 114 + i * 40,
                width: PANEL - 40,
                label: name.into(),
                action: Action::Scene(preset),
                selected: self.scene.preset == preset,
            });
        }
        for (y, action, label, selected) in [
            (282, Action::Bounces(-1), "-".into(), false),
            (
                326,
                Action::Aperture,
                format!("LENS  {:.2}", self.settings.aperture),
                self.settings.aperture > 0.0,
            ),
            (
                370,
                Action::Bvh,
                format!(
                    "BVH   {}",
                    if self.settings.accelerated {
                        "ON"
                    } else {
                        "OFF"
                    }
                ),
                self.settings.accelerated,
            ),
            (430, Action::Mode, self.settings.mode.name().into(), false),
            (490, Action::Exposure(-0.5), "-".into(), false),
            (548, Action::Experiment, "NEXT EXPERIMENT".into(), false),
        ] {
            let small = y == 282 || y == 490;
            buttons.push(Button {
                x,
                y,
                width: if small { 36 } else { PANEL - 40 },
                label,
                action,
                selected,
            });
        }
        for (y, action) in [(282, Action::Bounces(1)), (490, Action::Exposure(0.5))] {
            buttons.push(Button {
                x: x + PANEL - 76,
                y,
                width: 36,
                label: "+".into(),
                action,
                selected: false,
            });
        }
        buttons.push(Button {
            x: 20,
            y: 20,
            width: 156,
            label: if self.animate {
                "PAUSE LIGHT"
            } else {
                "ANIMATE LIGHT"
            }
            .into(),
            action: Action::Animate,
            selected: self.animate,
        });
        buttons.push(Button {
            x: width - PANEL + 20,
            y: 20,
            width: PANEL - 40,
            label: "SAVE FRAME [P]".into(),
            action: Action::Save,
            selected: false,
        });
        buttons
    }

    fn input(
        &mut self,
        window: &Window,
        dt: f32,
        frame: &mut Frame,
        size: (usize, usize),
        buttons: &[Button],
    ) {
        let mut actions = Vec::new();
        for (key, action) in [
            (Key::Space, Action::Animate),
            (Key::V, Action::Mode),
            (Key::B, Action::Bvh),
            (Key::LeftBracket, Action::Bounces(-1)),
            (Key::RightBracket, Action::Bounces(1)),
            (Key::D, Action::Aperture),
            (Key::Minus, Action::Exposure(-0.5)),
            (Key::Equal, Action::Exposure(0.5)),
            (Key::C, Action::Experiment),
            (Key::P, Action::Save),
            (Key::R, Action::Scene(self.scene.preset)),
        ] {
            if window.is_key_pressed(key, KeyRepeat::No) {
                actions.push(action);
            }
        }
        if window.is_key_pressed(Key::Tab, KeyRepeat::No) {
            let index = Preset::ALL
                .iter()
                .position(|p| *p == self.scene.preset)
                .unwrap();
            actions.push(Action::Scene(Preset::ALL[(index + 1) % Preset::ALL.len()]));
        }
        for (key, width) in [(Key::Key1, 480), (Key::Key2, 720), (Key::Key3, 1200)] {
            if window.is_key_pressed(key, KeyRepeat::No) {
                self.max_width = width;
            }
        }
        let mouse = window.get_mouse_pos(MouseMode::Discard);
        let left = window.get_mouse_down(MouseButton::Left);
        let right = window.get_mouse_down(MouseButton::Right);
        if left
            && !self.left_down
            && let Some((x, y)) = mouse
            && let Some(button) = buttons.iter().find(|b| b.contains(x, y))
        {
            actions.push(button.action);
        }
        for action in actions {
            self.action(action, frame);
        }

        let viewport = mouse.filter(|&(x, y)| {
            x >= 0.0
                && x < (size.0 - PANEL) as f32
                && y >= TOP as f32
                && y < (size.1 - BOTTOM) as f32
        });
        let axis = |positive, negative| {
            (window.is_key_down(positive) as i8 - window.is_key_down(negative) as i8) as f32
        };
        let mut yaw = dt * axis(Key::Right, Key::Left);
        let mut pitch = dt * axis(Key::Up, Key::Down);
        if left && let (Some((x, y)), Some((px, py))) = (viewport, self.pointer) {
            yaw -= (x - px) * 0.007;
            pitch += (y - py) * 0.005;
        }
        self.pointer = if left { viewport } else { None };
        let scroll = if viewport.is_some() {
            window.get_scroll_wheel().map_or(0.0, |v| v.1)
        } else {
            0.0
        };
        let zoom = scroll + dt * 8.0 * axis(Key::W, Key::S);
        if yaw != 0.0 || pitch != 0.0 || zoom != 0.0 {
            self.camera.orbit(yaw, pitch);
            self.camera.zoom(zoom);
            frame.restart();
        }
        if right
            && !self.right_down
            && let Some((x, y)) = viewport
        {
            let view = self.camera.view(frame.width, frame.height);
            let px = x / (size.0 - PANEL) as f32 * frame.width as f32;
            let py = (y - TOP as f32) / (size.1 - TOP - BOTTOM) as f32 * frame.height as f32;
            let ray = view.ray(px, py, Vec2::ZERO, self.settings.focus);
            if let Some((id, hit)) = self.scene.hit(ray, f32::INFINITY, true, &mut 0) {
                self.settings.focus =
                    ((ray.at(hit.distance) - view.origin).dot(view.forward)).clamp(0.1, 40.0);
                self.selected = format!(
                    "{} / FOCUS {:.2}m",
                    self.scene.materials[id].name(),
                    self.settings.focus
                );
                frame.restart();
            } else {
                self.selected = "SKY / NO SURFACE".into();
            }
        }
        self.left_down = left;
        self.right_down = right;
        if self.animate {
            self.light_angle += dt * 0.48;
            self.scene.move_light(self.light_angle);
            frame.restart();
        }
    }
}

struct Canvas {
    pixels: Vec<u32>,
    width: usize,
    height: usize,
}

impl Canvas {
    fn new(width: usize, height: usize) -> Self {
        Self {
            pixels: vec![BG; width * height],
            width,
            height,
        }
    }
    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: u32) {
        for row in y.min(self.height)..y.saturating_add(h).min(self.height) {
            let start = row * self.width + x.min(self.width);
            let end = row * self.width + x.saturating_add(w).min(self.width);
            self.pixels[start..end].fill(color);
        }
    }
    fn text(&mut self, x: usize, y: usize, text: &str, scale: usize, color: u32) {
        for (index, character) in text.chars().enumerate() {
            let left = x + index * 8 * scale;
            if left + 8 * scale > self.width {
                break;
            }
            if let Some(glyph) = BASIC_FONTS.get(character) {
                for (row, bits) in glyph.iter().enumerate() {
                    for column in 0..8 {
                        if bits & (1 << column) != 0 {
                            self.rect(left + column * scale, y + row * scale, scale, scale, color);
                        }
                    }
                }
            }
        }
    }
    fn paragraph(&mut self, x: usize, mut y: usize, text: &str, max_chars: usize) {
        let mut line = String::new();
        for word in text.split_whitespace() {
            if line.len() + word.len() + 1 > max_chars {
                self.text(x, y, &line, 1, MUTED);
                line.clear();
                y += 15;
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        self.text(x, y, &line, 1, MUTED);
    }

    fn compose(&mut self, viewer: &Viewer, frame: &Frame, milliseconds: f32, buttons: &[Button]) {
        self.pixels.fill(BG);
        let viewport_width = self.width - PANEL;
        let viewport_height = self.height - TOP - BOTTOM;
        for y in 0..viewport_height {
            let source_y = y * frame.height / viewport_height;
            for x in 0..viewport_width {
                self.pixels[(y + TOP) * self.width + x] =
                    frame.pixels[source_y * frame.width + x * frame.width / viewport_width];
            }
        }
        let panel_x = self.width - PANEL;
        self.rect(panel_x, TOP, PANEL, self.height - TOP, PANEL_BG);
        self.rect(panel_x, TOP, 1, self.height - TOP, 0x334053);
        self.text(200, 20, "MERIDIAN", 2, TEXT);
        self.text(200, 44, "LIGHT TRANSPORT LAB", 1, ACCENT);
        self.text(panel_x + 20, 88, "SCENE", 1, MUTED);
        self.text(panel_x + 20, 254, "LIGHT TRANSPORT", 1, MUTED);
        self.text(
            panel_x + 66,
            293,
            &format!("{} BOUNCES", viewer.settings.bounces),
            1,
            TEXT,
        );
        self.text(panel_x + 20, 410, "DIAGNOSTICS [V]", 1, MUTED);
        self.text(panel_x + 20, 470, "EXPOSURE", 1, MUTED);
        self.text(
            panel_x + 84,
            501,
            &format!("{:+.1} EV", viewer.settings.exposure),
            1,
            TEXT,
        );
        let experiment = &EXPERIMENTS[viewer.experiment];
        self.text(panel_x + 20, 603, experiment.title, 1, ACCENT);
        self.paragraph(panel_x + 20, 628, experiment.text, (PANEL - 40) / 8);
        for button in buttons {
            self.rect(
                button.x,
                button.y,
                button.width,
                32,
                if button.selected { 0x35463f } else { 0x263142 },
            );
            if button.selected {
                self.rect(button.x, button.y, 3, 32, ACCENT);
            }
            self.text(
                button.x + 12,
                button.y + 12,
                &button.label,
                1,
                if button.selected { ACCENT } else { TEXT },
            );
        }
        // A small telemetry card keeps the image itself unobstructed.
        let tests = frame.stats.primitive_tests as f64 / frame.stats.rays.max(1) as f64;
        let telemetry = format!(
            "{} SPP   {:.1} MS/PASS   {} OBJECTS   {:.1} TESTS/RAY",
            frame.samples,
            milliseconds,
            viewer.scene.shapes.len(),
            tests
        );
        self.rect(
            12,
            TOP + 12,
            (telemetry.len() * 8 + 20).min(viewport_width - 24),
            46,
            BG,
        );
        self.text(
            22,
            TOP + 22,
            &telemetry
                .chars()
                .take((viewport_width - 44) / 8)
                .collect::<String>(),
            1,
            TEXT,
        );
        self.text(
            22,
            TOP + 39,
            &viewer
                .selected
                .chars()
                .take((viewport_width - 44) / 8)
                .collect::<String>(),
            1,
            MUTED,
        );
        self.text(
            16,
            self.height - 27,
            if viewport_width >= 620 {
                "DRAG orbit   SCROLL zoom   RIGHT-CLICK focus   1/2/3 quality"
            } else {
                "DRAG orbit / RIGHT-CLICK focus"
            },
            1,
            MUTED,
        );
        if !viewer.message.is_empty() {
            self.rect(12, self.height - 86, viewport_width - 24, 30, BG);
            self.text(
                22,
                self.height - 75,
                &viewer
                    .message
                    .chars()
                    .take((viewport_width - 44) / 8)
                    .collect::<String>(),
                1,
                ACCENT,
            );
        }
    }
}

pub fn run(options: Options) -> Result<(), Box<dyn Error>> {
    let mut viewer = Viewer::new(options);
    let mut window = Window::new(
        "Meridian | Light Transport Lab",
        1240,
        800,
        WindowOptions {
            resize: true,
            ..WindowOptions::default()
        },
    )?;
    window.set_target_fps(60);
    let mut canvas = Canvas::new(1240, 800);
    let mut frame = Frame::new(1, 1);
    let mut last_frame = Instant::now();
    let mut last_title = Instant::now();
    let mut milliseconds = 0.0;
    while window.is_open() && !window.is_key_down(Key::Escape) {
        let size = window.get_size();
        if size.0 < 700 || size.1 < 760 {
            let mut small = Canvas::new(size.0.max(1), size.1.max(1));
            small.text(20, 30, "Resize to at least 700 x 760", 1, TEXT);
            window.update_with_buffer(&small.pixels, small.width, small.height)?;
            last_frame = Instant::now();
            continue;
        }
        if size != (canvas.width, canvas.height) {
            canvas = Canvas::new(size.0, size.1);
        }
        let now = Instant::now();
        let dt = now.duration_since(last_frame).as_secs_f32().min(0.1);
        last_frame = now;
        let buttons = viewer.buttons(size.0);
        viewer.input(&window, dt, &mut frame, size, &buttons);
        let vw = size.0 - PANEL;
        let vh = size.1 - TOP - BOTTOM;
        let scale = (viewer.max_width as f32 / vw.max(vh) as f32).min(1.0);
        let (width, height) = (
            (vw as f32 * scale).round() as usize,
            (vh as f32 * scale).round() as usize,
        );
        if (width, height) != (frame.width, frame.height) {
            frame = Frame::new(width.max(1), height.max(1));
        }
        if frame.samples < SAMPLE_LIMIT {
            let start = Instant::now();
            frame.sample(&viewer.scene, viewer.camera, &viewer.settings);
            milliseconds = start.elapsed().as_secs_f32() * 1000.0;
        }
        canvas.compose(&viewer, &frame, milliseconds, &viewer.buttons(size.0));
        if last_title.elapsed().as_secs_f32() > 0.25 {
            window.set_title(&format!(
                "Meridian | {} | {} | {} spp | {} bounces | BVH {}",
                viewer.scene.preset.name(),
                viewer.settings.mode.name(),
                frame.samples,
                viewer.settings.bounces,
                if viewer.settings.accelerated {
                    "ON"
                } else {
                    "OFF"
                }
            ));
            last_title = Instant::now();
        }
        window.update_with_buffer(&canvas.pixels, canvas.width, canvas.height)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_actions_invalidate_transport_but_exposure_preserves_it() {
        let mut viewer = Viewer::new(Options::default());
        let mut frame = Frame::new(24, 16);
        frame.sample(&viewer.scene, viewer.camera, &viewer.settings);
        viewer.action(Action::Exposure(0.5), &mut frame);
        assert_eq!(frame.samples, 1);
        viewer.action(Action::Bounces(-1), &mut frame);
        assert_eq!(frame.samples, 0);
        viewer.action(Action::Experiment, &mut frame);
        assert_eq!(viewer.scene.preset, Preset::Cornell);
        viewer.action(Action::Experiment, &mut frame);
        assert_eq!(viewer.settings.mode, ViewMode::Cost);
        viewer.action(Action::Experiment, &mut frame);
        assert_eq!(viewer.settings.aperture, 0.15);
    }
}
