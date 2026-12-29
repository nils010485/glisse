use gtk::cairo::ImageSurface;

use crate::mouse::models::Model;

use super::super::shell::Color;
use super::raster;

// Family sketches, not measurements. All anchors are in the SVG's 380 × 720 space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shape {
    outline: &'static str,
    split: &'static str,
    axis: f64,
    front: f64,
    rear: f64,
    pub scale: f64,
}

impl Shape {
    pub fn for_model(model: Option<Model>) -> Self {
        // Use the catalogue name: Zero EX shares Duckbill firmware, and the
        // Dragonfly F1 revisions have several different firmware tags.
        let name = model.map_or("", |m| m.name);
        let family = name.split_ascii_whitespace().next().unwrap_or_default();
        let (outline, split, axis, front, rear) = match family {
            "Arc" => ("arc", "arch", 190., 34., 40.),
            "Dragonfly" => ("dragonfly", "round", 190., 20., 24.),
            "Duckbill" => ("duckbill", "sweep", 190., 39., 29.),
            "F1" => ("f1", "wing", 190., 27., 27.),
            "Fierce" => ("fierce", "wing", 190., 19., 30.),
            "Ghost" => ("ghost", "arch", 190., 40., 37.),
            "Phantom" => ("phantom", "sweep", 190., 26., 22.),
            "U2" => ("u2", "round", 190., 41., 44.),
            "X1" | "X1E" => ("x1", "sweep", 190., 27., 33.),
            "Y9" => ("y9", "arch", 176., 26., 35.),
            "Z1" => ("z1", "round", 169., 42., 48.),
            "Zero" => ("zero", "wing", 190., 46., 42.),
            _ => ("a9", "round", 190., 14., 18.),
        };
        let scale = if name.contains(" Mini") { 0.92 } else { 1. };
        Self {
            outline,
            split,
            axis,
            front,
            rear,
            scale,
        }
    }

    pub fn buttons(self) -> [(f64, f64); 6] {
        [
            (self.axis - 90., 148.),
            (self.axis + 90., 148.),
            (self.axis, 123.),
            (self.rear, 363.),
            (self.front, 262.),
            (190., 457.),
        ]
    }
}

#[derive(Clone)]
pub(super) struct MouseArt {
    pub surface: ImageSurface,
    pub shape: Shape,
    pub color: Color,
}

impl MouseArt {
    pub fn new(shape: Shape, color: Color) -> Self {
        let [light, base, shade, rim] = color.tones();
        let metallic = matches!(
            color,
            Color::MetalPurple | Color::MetalRed | Color::Silver | Color::Blaze
        );
        let svg = format!(
            include_str!("../../../assets/mouse.svg"),
            outline = shape.outline,
            split = shape.split,
            axis = shape.axis,
            front = shape.front,
            rear = shape.rear,
            light = light,
            base = base,
            shade = shade,
            rim = rim,
            sheen = if metallic { "1" } else { "0" },
            mark = match color {
                Color::BlackGold | Color::WhiteGold | Color::MetalPurple => "e9c47d",
                _ => "0a1124",
            },
        );
        Self {
            surface: raster(svg),
            shape,
            color,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::models::MODELS;

    #[test]
    fn catalogue_families_use_declared_svg_shapes() {
        let svg = include_str!("../../../assets/mouse.svg");
        for &model in MODELS {
            let shape = Shape::for_model(Some(model));
            assert_eq!(
                shape.outline == "a9",
                model.name.starts_with("A9"),
                "{}",
                model.name
            );
            for id in [shape.outline, shape.split] {
                assert!(
                    svg.contains(&format!("<path id=\"{id}\"")),
                    "{}: {id}",
                    model.name
                );
            }
        }
        let zero = Model::try_from([1, 4]).unwrap();
        assert_eq!(Shape::for_model(Some(zero)).outline, "zero");
        let mini = Model::try_from([1, 27]).unwrap();
        assert!(Shape::for_model(Some(mini)).scale < Shape::for_model(Some(Model::legacy())).scale);
    }
}
