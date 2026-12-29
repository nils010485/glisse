mod map;
mod mouse;

use std::cell::{Cell, RefCell};
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

use gtk::cairo::{
    Context, Format, ImageSurface, LineCap, LineJoin, LinearGradient, Matrix, RadialGradient,
};
use gtk::gdk_pixbuf::Pixbuf;
use gtk::{glib, prelude::*};

use crate::mouse::models::Model;

use super::{Page, shell::Color};
use mouse::{MouseArt, Shape};

pub(super) fn icon(page: Page) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(20)
        .content_height(20)
        .valign(gtk::Align::Center)
        .build();
    area.set_draw_func(move |widget, c, _, _| {
        c.set_source_color(&widget.color());
        c.set_line_width(1.65);
        c.set_line_cap(LineCap::Round);
        c.set_line_join(LineJoin::Round);
        c.translate(10., 10.);
        match page {
            Page::Dpi => {
                c.arc(0., 0., 6.5, 0., TAU);
                for _ in 0..4 {
                    c.move_to(5., 0.);
                    c.line_to(8.7, 0.);
                    c.rotate(PI / 2.);
                }
                c.stroke().unwrap();
                c.arc(0., 0., 1.8, 0., TAU);
                c.fill().unwrap();
            }
            Page::Performance => {
                c.arc(0., 1., 8., 0.8 * PI, 2.2 * PI);
                c.line_to(-6.48, 5.7);
                c.move_to(0., 1.);
                c.line_to(4., -3.);
                c.stroke().unwrap();
                c.arc(0., 1., 1.6, 0., TAU);
                c.fill().unwrap();
            }
            Page::Buttons => {
                c.arc(0., -2.5, 5.6, PI, TAU);
                c.arc(0., 2.5, 5.6, 0., PI);
                c.close_path();
                c.move_to(0., -4.7);
                c.line_to(0., -1.6);
            }
            Page::Profiles => {
                c.move_to(-8., -3.5);
                c.line_to(0., -7.5);
                c.line_to(8., -3.5);
                c.line_to(0., 0.5);
                c.close_path();
                for y in [0.2, 4.] {
                    c.move_to(-8., y);
                    c.line_to(0., y + 4.);
                    c.line_to(8., y);
                }
            }
            Page::Macros => {
                for y in [-4.7, 0., 4.7] {
                    c.move_to(-8., y);
                    c.line_to(if y < 0. { 6. } else { -2. }, y);
                }
                c.move_to(2., -0.8);
                c.line_to(8., 2.8);
                c.line_to(2., 6.4);
                c.close_path();
            }
            Page::Power => {
                c.rectangle(-8., -5., 14., 10.);
                c.move_to(8.5, -1.7);
                c.line_to(8.5, 1.7);
                c.stroke().unwrap();
                c.rectangle(-5.65, -2.65, 7.3, 5.3);
                c.fill().unwrap();
            }
            Page::Lighting => {
                c.arc(0., -2.7, 5.3, PI * 0.79, PI * 2.21);
                c.curve_to(3.1, 2., 2.7, 2.5, 2.7, 4.);
                c.line_to(-2.7, 4.);
                c.curve_to(-2.7, 2.5, -3.1, 2., -4.19, 0.55);
                c.move_to(-1.9, 7.5);
                c.line_to(1.9, 7.5);
                c.move_to(-1.8, -2.5);
                c.line_to(0., -0.7);
                c.line_to(1.8, -2.5);
            }
            Page::Updates => {
                c.arc(0., 0., 7.75, -0.03, 1.81 * PI);
                c.line_to(2.6, -4.35);
                c.move_to(6.4, -4.35);
                c.line_to(6.4, -8.2);
                c.move_to(0., -4.);
                c.line_to(0., 3.5);
                c.move_to(-3., 0.5);
                c.line_to(0., 3.5);
                c.line_to(3., 0.5);
            }
            Page::Preferences => {
                for (y, x) in [(-5.5, -2.5), (0., 3.), (5.5, -3.5)] {
                    c.move_to(-8., y);
                    c.line_to(x - 2., y);
                    c.move_to(x + 2., y);
                    c.line_to(8., y);
                    c.new_sub_path();
                    c.arc(x, y, 1.9, 0., TAU);
                }
            }
        }
        c.stroke().unwrap();
    });
    area
}

pub(super) fn artwork(data: &'static [u8], size: i32) -> gtk::Image {
    let source = Pixbuf::from_read(std::io::Cursor::new(data)).unwrap();
    let icon = gtk::Image::from_paintable(Some(&gtk::gdk::Texture::for_pixbuf(&source)));
    icon.set_pixel_size(size);
    icon
}

pub(super) fn binding(index: usize) -> gtk::DrawingArea {
    let glyph = gtk::DrawingArea::builder()
        .content_width(26)
        .content_height(32)
        .valign(gtk::Align::Center)
        .build();
    glyph.add_css_class("binding-image");
    glyph.set_draw_func(move |w, c, _, _| {
        c.set_line_width(1.5);
        c.set_line_cap(LineCap::Round);
        c.set_source_color(&w.color());
        c.arc(13., 11., 9., PI, TAU);
        c.arc(13., 21., 9., 0., PI);
        c.close_path();
        c.stroke().unwrap();
        c.move_to(4., 15.);
        c.line_to(22., 15.);
        c.move_to(13., 2.);
        c.line_to(13., 15.);
        c.stroke().unwrap();
        c.set_source_rgb(0.23, 0.53, 1.);
        match index {
            0 | 1 => {
                if index == 1 {
                    c.translate(26., 0.);
                    c.scale(-1., 1.);
                }
                c.move_to(5.5, 13.5);
                c.line_to(5.5, 11.);
                c.arc(13., 11., 7.5, PI, 1.44 * PI);
                c.line_to(11.5, 13.5);
                c.fill().unwrap();
            }
            2 => {
                c.set_line_width(4.);
                c.move_to(13., 7.);
                c.line_to(13., 11.);
                c.stroke().unwrap();
            }
            3 | 4 => {
                c.set_line_width(2.5);
                let y = if index == 3 { 19. } else { 12. };
                c.move_to(1.5, y);
                c.line_to(1.5, y + 4.);
                c.stroke().unwrap();
            }
            _ => {
                c.arc(13., 22., 3., 0., TAU);
                c.fill().unwrap();
            }
        }
    });
    glyph
}

pub(super) fn mode(index: usize) -> gtk::DrawingArea {
    let glyph = gtk::DrawingArea::builder()
        .content_width(32)
        .content_height(24)
        .valign(gtk::Align::Center)
        .build();
    glyph.set_draw_func(move |w, c, _, _| {
        let color = w.color();
        c.set_line_cap(LineCap::Round);
        c.set_line_join(LineJoin::Round);
        let count = if index == 3 { 4 } else { 3 };
        for i in 0..count {
            let opacity = if i <= index { 1. } else { 0.19 };
            c.set_source_rgba(
                color.red().into(),
                color.green().into(),
                color.blue().into(),
                opacity,
            );
            let x = i as f64 * 24. / (count as f64) + 3.;
            c.move_to(x, 19.);
            c.line_to(x + 7., 5.);
            c.set_line_width(4.);
            c.stroke().unwrap();
        }
    });
    glyph
}

// Keep the converted Cairo pixels, not a pixbuf conversion on every frame.
fn raster(data: impl AsRef<[u8]> + Send + 'static) -> ImageSurface {
    let pixbuf = Pixbuf::from_read(std::io::Cursor::new(data)).unwrap();
    let surface = ImageSurface::create(Format::ARgb32, pixbuf.width(), pixbuf.height()).unwrap();
    let c = Context::new(&surface).unwrap();
    c.set_source_pixbuf(&pixbuf, 0., 0.);
    c.paint().unwrap();
    surface
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Pose {
    angle: f64,
    x: f64,
    y: f64,
    lift: f64,
}

impl Pose {
    fn resting(angle: f64) -> Self {
        Self {
            angle,
            ..Self::default()
        }
    }

    fn approach(&mut self, target: Self, blend: f64) {
        let ease = |v: f64, end: f64| {
            if (end - v).abs() < 0.001 {
                end
            } else {
                v + (end - v) * blend
            }
        };
        self.angle = ease(self.angle, target.angle);
        self.x = ease(self.x, target.x);
        self.y = ease(self.y, target.y);
        self.lift = ease(self.lift, target.lift);
    }
}

struct Scene {
    mouse: RefCell<MouseArt>,
    pose: Cell<Pose>,
    target: Cell<Pose>,
    highlight: Cell<Option<usize>>,
    motion: Cell<bool>,
    tick: RefCell<Option<gtk::TickCallbackId>>,
}

impl Scene {
    fn settle(&self, area: &gtk::Widget) {
        if let Some(tick) = self.tick.take() {
            tick.remove();
        }
        let rest = Pose::resting(self.target.get().angle);
        self.target.set(rest);
        self.pose.set(rest);
        area.queue_draw();
    }

    fn pointer(self: &Rc<Self>, controller: &gtk::EventControllerMotion, x: f64, y: f64) {
        let Some(area) = controller.widget() else {
            return;
        };
        // The setup wizard sets the window class before Studio exists.
        if !self.motion.get() || area.root().is_some_and(|root| root.has_css_class("still")) {
            return;
        }
        let normalize = |p: f64, size: i32| (2. * p / f64::from(size.max(1)) - 1.).clamp(-1., 1.);
        self.target.set(Pose {
            angle: self.target.get().angle,
            x: normalize(x, area.width()),
            y: normalize(y, area.height()),
            lift: 1.,
        });
        self.animate(&area);
    }

    fn animate(self: &Rc<Self>, area: &gtk::Widget) {
        if self.tick.borrow().is_some() || self.pose.get() == self.target.get() {
            return;
        }
        let scene = self.clone();
        let last = Cell::new(None);
        let id = area.add_tick_callback(move |widget, clock| {
            let now = clock.frame_time();
            let elapsed = now - last.replace(Some(now)).unwrap_or(now - 16_667);
            let mut pose = scene.pose.get();
            let target = scene.target.get();
            pose.approach(target, 1. - (-elapsed as f64 / 60_000.).exp());
            scene.pose.set(pose);
            widget.queue_draw();
            if pose == target {
                scene.tick.take();
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
        self.tick.replace(Some(id));
    }
}

#[derive(Clone)]
pub(super) struct Illustration {
    pub area: gtk::DrawingArea,
    scene: Rc<Scene>,
}

impl Illustration {
    const DPI_ANGLE: f64 = 0.37;

    pub fn new() -> Self {
        let area = gtk::DrawingArea::new();
        area.add_css_class("mouse-illustration");
        let texture = raster(include_bytes!("../../assets/current.png"));
        let rest = Pose::resting(Self::DPI_ANGLE);
        let scene = Rc::new(Scene {
            mouse: RefCell::new(MouseArt::new(Shape::for_model(None), Color::Black)),
            pose: Cell::new(rest),
            target: Cell::new(rest),
            highlight: Cell::new(None),
            motion: Cell::new(true),
            tick: RefCell::new(None),
        });
        let view = scene.clone();
        area.set_draw_func(move |_, c, w, h| {
            let pose = view.pose.get();
            let (w, h) = (f64::from(w), f64::from(h));
            c.save().unwrap();
            c.translate(-3. - 2. * pose.x, -3. - 2. * pose.y);
            c.scale(
                (w + 6.) / f64::from(texture.width()),
                (h + 6.) / f64::from(texture.height()),
            );
            c.set_source_surface(&texture, 0., 0.).unwrap();
            c.paint().unwrap();
            c.restore().unwrap();

            c.translate(w / 2., h / 2.);
            let scale = (w / 690.).min(h / 836.);
            c.scale(scale, scale);
            glow(c, (0., -10.), (480., 390.), BLUE, 0.56);
            draw_mouse(c, &view.mouse.borrow(), pose, view.highlight.get());
        });

        let pointer = gtk::EventControllerMotion::new();
        let enter = scene.clone();
        pointer.connect_enter(move |controller, x, y| enter.pointer(controller, x, y));
        let motion = scene.clone();
        pointer.connect_motion(move |controller, x, y| motion.pointer(controller, x, y));
        let leave = scene.clone();
        pointer.connect_leave(move |controller| {
            if let Some(area) = controller.widget() {
                leave.target.set(Pose::resting(leave.target.get().angle));
                leave.animate(&area);
            }
        });
        area.add_controller(pointer);
        let hidden = scene.clone();
        area.connect_unmap(move |area| hidden.settle(area.upcast_ref()));
        Self { area, scene }
    }

    pub fn set_shell(&self, model: Option<Model>, color: Color) {
        let shape = Shape::for_model(model);
        let mut mouse = self.scene.mouse.borrow_mut();
        if mouse.shape != shape || mouse.color != color {
            *mouse = MouseArt::new(shape, color);
            self.area.queue_draw();
        }
    }

    pub fn color(&self) -> Color {
        self.scene.mouse.borrow().color
    }

    pub fn button_map(&self, keys: &[gtk::ToggleButton]) -> gtk::DrawingArea {
        map::button_map(self.scene.mouse.borrow().clone(), keys)
    }

    pub fn set_motion(&self, enabled: bool) {
        if self.scene.motion.replace(enabled) && !enabled {
            self.scene.settle(self.area.upcast_ref());
        }
    }

    pub fn turn(&self, page: Page, animate: bool) {
        let angle = match page {
            Page::Dpi => Self::DPI_ANGLE,
            Page::Buttons => 0.,
            Page::Performance => -0.18,
            Page::Profiles => -0.10,
            Page::Power => -0.29,
            Page::Macros => 0.17,
            Page::Lighting => 0.30,
            Page::Updates => -0.22,
            Page::Preferences => 0.24,
        };
        self.scene.target.set(Pose {
            angle,
            ..self.scene.target.get()
        });
        let area = self.area.upcast_ref();
        if animate && self.scene.motion.get() && self.area.is_mapped() {
            self.scene.animate(area);
        } else {
            self.scene.settle(area);
        }
    }

    pub fn point_to(&self, index: Option<usize>) {
        if self.scene.highlight.replace(index) != index {
            self.area.queue_draw();
        }
    }
}

pub(super) fn dot_grid(c: &Context, width: i32, height: i32) {
    c.set_source_rgba(0.65, 0.75, 0.92, 0.14);
    for x in (16..width - 7).step_by(16) {
        for y in (16..height - 7).step_by(16) {
            c.rectangle(f64::from(x), f64::from(y), 1.3, 1.3);
        }
    }
    c.fill().unwrap();
}

const BLUE: (f64, f64, f64) = (0.16, 0.48, 1.);
const INK: (f64, f64, f64) = (0.004, 0.014, 0.05);

fn glow(c: &Context, center: (f64, f64), radii: (f64, f64), color: (f64, f64, f64), alpha: f64) {
    c.save().unwrap();
    c.translate(center.0, center.1);
    c.scale(radii.0, radii.1);
    let gradient = RadialGradient::new(0., 0., 0., 0., 0., 1.);
    let (r, g, b) = color;
    gradient.add_color_stop_rgba(0., r, g, b, alpha);
    gradient.add_color_stop_rgba(0.5, r, g, b, 0.54 * alpha);
    gradient.add_color_stop_rgba(1., r, g, b, 0.);
    c.set_source(&gradient).unwrap();
    c.rectangle(-1., -1., 2., 2.);
    c.fill().unwrap();
    c.restore().unwrap();
}

fn draw_mouse(c: &Context, art: &MouseArt, pose: Pose, index: Option<usize>) {
    let Pose { angle, x, y, lift } = pose;
    let rotation = angle + 0.075 * x;
    let mouse = &art.surface;
    c.save().unwrap();
    c.scale(art.shape.scale, art.shape.scale);
    c.save().unwrap();
    c.translate(-12. * x, 24. - 8. * y + 12. * lift);
    c.rotate(rotation);
    glow(c, (0., 0.), (266., 370.), INK, 0.85);
    glow(c, (0., 182.), (221., 180.), INK, 0.96);
    c.restore().unwrap();

    c.translate(15. * x, 10. * y - 9. * lift);
    c.rotate(rotation);
    c.transform(Matrix::new(
        1. - x * x * 0.035,
        -0.026 * y,
        0.028 * x,
        1. - y * y * 0.029,
        0.,
        0.,
    ));
    // Everything from the bevel to the hit indicators shares mouse.svg coordinates.
    c.translate(-190., -360.);
    let bevel = LinearGradient::new(0., 0., 190., 720.);
    bevel.add_color_stop_rgb(0., 0.18, 0.27, 0.45);
    bevel.add_color_stop_rgb(0.7, 0.02, 0.04, 0.09);
    bevel.add_color_stop_rgb(1., 0.04, 0.11, 0.26);
    c.set_source(&bevel).unwrap();
    c.mask_surface(mouse, -8. * x, 9. - 4. * y).unwrap();
    c.set_source_surface(mouse, 0., 0.).unwrap();
    c.paint().unwrap();

    let (sx, sy) = (108. + 140. * x, 198. + 220. * y);
    let sheen = RadialGradient::new(sx, sy, 0., sx, sy, 312.);
    sheen.add_color_stop_rgba(0., 0.78, 0.89, 1., 0.11 + 0.14 * lift);
    sheen.add_color_stop_rgba(1., 0.44, 0.66, 1., 0.);
    c.set_source(&sheen).unwrap();
    c.mask_surface(mouse, 0., 0.).unwrap();

    if let Some(i) = index {
        marker(c, art.shape, i);
    }
    c.restore().unwrap();
}

fn marker(c: &Context, shape: Shape, index: usize) {
    let (x, y) = shape.buttons()[index];
    c.set_line_cap(LineCap::Round);
    glow(c, (x, y), (92., 92.), BLUE, 0.92);
    c.set_source_rgba(0.55, 0.83, 1., 0.85);
    c.set_line_width(4.);
    if index == 5 {
        // The underside switch is seen through the shell.
        c.set_dash(&[9., 12.], 0.);
    }
    c.arc(x, y, 47., 0., TAU);
    c.stroke().unwrap();
    c.set_dash(&[], 0.);
    c.arc(x, y, 25., 0., TAU);
    c.set_source_rgb(0.12, 0.42, 1.);
    c.fill_preserve().unwrap();
    c.set_source_rgb(0.96, 0.99, 1.);
    c.set_line_width(7.);
    c.stroke().unwrap();
    c.arc(x, y, 8., 0., TAU);
    c.fill().unwrap();
}

pub(super) fn radio_scene(wireless: bool, scanning: bool, animate: bool) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(202)
        .content_height(112)
        .build();
    let mouse = MouseArt::new(Shape::for_model(None), Color::Black);
    let receiver = raster(include_bytes!("../../assets/receiver.svg"));
    let pulse = scanning && animate;
    if pulse {
        let tick = Rc::new(Cell::new(None));
        let active = tick.clone();
        area.connect_map(move |area| {
            active.set(Some(area.add_tick_callback(|area, _| {
                area.queue_draw();
                glib::ControlFlow::Continue
            })));
        });
        area.connect_unmap(move |_| {
            if let Some(id) = tick.take() {
                id.remove();
            }
        });
    }
    area.set_draw_func(move |area, c, w, h| {
        const PERIOD_US: i64 = 1_650_000;
        let phase = if pulse {
            area.frame_clock()
                .map(|clock| (clock.frame_time() % PERIOD_US) as f64 / PERIOD_US as f64)
        } else {
            None
        };
        c.translate(f64::from(w) / 2., f64::from(h) / 2.);
        let scale = (f64::from(w) / 202.).min(f64::from(h) / 112.);
        c.scale(scale, scale);
        c.translate(-101., -56.);
        draw_radio(c, &mouse, &receiver, wireless, phase);
    });
    area
}

fn draw_radio(
    c: &Context,
    mouse: &MouseArt,
    receiver: &ImageSurface,
    wireless: bool,
    phase: Option<f64>,
) {
    glow(c, (49., 61.), (49., 50.), BLUE, 0.30);
    glow(c, (150., 54.), (52., 54.), BLUE, 0.41);
    glow(c, (47., 89.), (39., 12.), INK, 0.92);
    glow(c, (52., 85.), (30., 10.), INK, 0.83);
    c.save().unwrap();
    c.translate(5., 17.);
    let scale = 78. / f64::from(receiver.width());
    c.scale(scale, scale);
    c.set_source_surface(receiver, 0., 0.).unwrap();
    c.paint().unwrap();
    c.restore().unwrap();
    c.save().unwrap();
    c.translate(59., 68.);
    c.rotate(-0.49);
    glow(c, (0., 0.), (28., 9.), BLUE, 0.42);
    c.restore().unwrap();

    c.set_line_cap(LineCap::Round);
    let (angle, y, height) = if wireless {
        signal(c, phase);
        (-0.34, 55., 93.)
    } else {
        cable(c, phase);
        (-0.55, 61.5, 89.)
    };
    c.translate(155., y);
    c.scale(height / 720., height / 720.);
    draw_mouse(c, mouse, Pose::resting(angle), None);
}

fn signal(c: &Context, phase: Option<f64>) {
    let beam = phase.map(|t| {
        let x = 68. + t * 70.;
        glow(c, (x, 55.), (15., 15.), BLUE, 0.5 * (PI * t).sin());
        x
    });
    let intensity = |x: f64| beam.map_or(0., |pos| (1. - (pos - x).abs() / 12.).max(0.));
    c.set_line_width(1.75);
    for (i, radius) in [5., 11., 17.].into_iter().enumerate() {
        let energy = intensity(81. + radius);
        c.set_source_rgba(
            0.26 + 0.52 * energy,
            0.63 + 0.32 * energy,
            1.,
            1. - 0.12 * i as f64,
        );
        c.arc(81., 55., radius, -0.76, 0.76);
        c.stroke().unwrap();
    }
    for x in [105., 111., 117., 123.] {
        let energy = intensity(x);
        c.set_source_rgb(0.32 + energy * 0.56, 0.67 + energy * 0.29, 1.);
        c.arc(x, 55., 1.15 + energy * 0.75, 0., TAU);
        c.fill().unwrap();
    }
}

fn cable(c: &Context, phase: Option<f64>) {
    c.save().unwrap();
    c.move_to(59., 72.);
    c.curve_to(79., 91., 94., 78., 91., 46.);
    c.curve_to(87., 8., 116., -4., 133., 25.);
    for (width, (r, g, b)) in [
        (8., (0.03, 0.05, 0.10)),
        (6., (0.23, 0.33, 0.52)),
        (4., (0.09, 0.15, 0.28)),
        (1., (0.22, 0.4, 0.72)),
    ] {
        c.set_line_width(width);
        c.set_source_rgb(r, g, b);
        c.stroke_preserve().unwrap();
    }
    if let Some(t) = phase {
        c.set_dash(&[13., 180.], 15. - 180. * t);
        c.set_source_rgba(0.14, 0.52, 1., 0.75);
        c.set_line_width(5.);
        c.stroke_preserve().unwrap();
        c.set_source_rgb(0.6, 0.91, 1.);
        c.set_line_width(1.6);
        c.stroke_preserve().unwrap();
    }
    c.new_path();
    c.restore().unwrap();
    for (x, y, angle) in [(60., 73., -0.94), (132., 24., 2.59)] {
        c.save().unwrap();
        c.translate(x, y);
        c.rotate(angle);
        let grip = LinearGradient::new(-5., 0., 5., 0.);
        grip.add_color_stop_rgb(0., 0.13, 0.19, 0.35);
        grip.add_color_stop_rgb(0.3, 0.37, 0.48, 0.66);
        grip.add_color_stop_rgb(1., 0.03, 0.05, 0.10);
        c.set_source(&grip).unwrap();
        c.rectangle(-5., -2., 10., 11.);
        c.fill().unwrap();
        c.set_source_rgb(0.25, 0.56, 1.);
        c.rectangle(-5., 6., 10., 1.);
        c.fill().unwrap();
        c.restore().unwrap();
    }
}
