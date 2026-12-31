//! Small drawing helpers for the slide kit and the template art. Boxes are given on a 960×540
//! slide and scaled to the deck's own size. Colours are theme slots, so a theme change recolours
//! what was drawn.

use deckcraft_color::{ColorTransform, Rgba, SchemeSlot};
use deckcraft_geom::{Size, Xfrm};
use deckcraft_model::style::{Gradient, GradientShape, GradientStop};
use deckcraft_model::text::{Align, Anchor, AutoFit, Bullet, Paragraph, Run, RunProps, TextBody};
use deckcraft_model::{ColorRef, CustomPath, Fill, Geom, Line, Shape, Theme};

/// Maps the 960×540 design grid onto a slide.
#[derive(Clone, Copy)]
pub struct Grid {
    sx: f64,
    sy: f64,
}

impl Grid {
    pub fn new(size: Size) -> Self {
        Grid { sx: size.width / 960.0, sy: size.height / 540.0 }
    }

    pub fn rect(&self, x: f64, y: f64, w: f64, h: f64) -> Xfrm {
        Xfrm::new(x * self.sx, y * self.sy, w * self.sx, h * self.sy)
    }

    /// Text size in points, following the slide's height and width.
    pub fn pt(&self, size: f64) -> f64 {
        (size * self.sx.min(self.sy)).max(1.0)
    }
}

pub fn slot(s: SchemeSlot) -> ColorRef {
    ColorRef::scheme(s)
}

/// Accent `i` (0-based), cycling through the six.
pub fn accent_slot(i: usize) -> SchemeSlot {
    match i % 6 {
        0 => SchemeSlot::Accent1,
        1 => SchemeSlot::Accent2,
        2 => SchemeSlot::Accent3,
        3 => SchemeSlot::Accent4,
        4 => SchemeSlot::Accent5,
        _ => SchemeSlot::Accent6,
    }
}

pub fn alpha(c: ColorRef, percent: f64) -> ColorRef {
    c.with(ColorTransform::Alpha((percent * 1000.0) as i32))
}

pub fn solid(c: ColorRef) -> Fill {
    Fill::solid(c)
}

pub fn accent(i: usize) -> Fill {
    Fill::solid(slot(accent_slot(i)))
}

pub fn tint(i: usize, percent: f64) -> Fill {
    Fill::solid(alpha(slot(accent_slot(i)), percent))
}

fn luminance(c: Rgba) -> f64 {
    let lin = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

fn contrast(a: f64, b: f64) -> f64 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The text colour that reads better on a fill of `fill_slot` under `theme`: its light or its
/// dark colour.
pub fn on(theme: &Theme, fill_slot: SchemeSlot) -> ColorRef {
    let back = luminance(theme.colors.get(fill_slot));
    let light = contrast(back, luminance(theme.colors.get(SchemeSlot::Lt1)));
    let dark = contrast(back, luminance(theme.colors.get(SchemeSlot::Dk1)));
    slot(if light >= dark { SchemeSlot::Lt1 } else { SchemeSlot::Dk1 })
}

/// Accent `i` as large text on the slide background (the theme's light colour): darkened when
/// it would be hard to read there, and the text colour when that isn't enough either.
pub fn readable(theme: &Theme, i: usize) -> ColorRef {
    let back = luminance(theme.colors.get(SchemeSlot::Lt1));
    let base = slot(accent_slot(i));
    [base.clone(), base.clone().with(ColorTransform::LumMod(75_000)), base.with(ColorTransform::LumMod(55_000))]
        .into_iter()
        .find(|c| contrast(back, luminance(c.resolve(&theme.colors, None))) >= 3.0)
        .unwrap_or_else(|| slot(SchemeSlot::Tx1))
}

/// A preset shape with a fill and no outline.
pub fn shape(preset: &str, rect: Xfrm, fill: Fill) -> Shape {
    Shape { xfrm: Some(rect), geom: Geom::preset(preset), fill: Some(fill), line: Some(Line::none()), ..Default::default() }
}

/// A custom path on a `w`×`h` canvas stretched into `rect`.
pub fn path(rect: Xfrm, w: f64, h: f64, d: &str, fill: Fill) -> Shape {
    Shape {
        xfrm: Some(rect),
        geom: Geom::Custom { paths: vec![CustomPath { w, h, d: d.into(), stroke: false, ..Default::default() }] },
        fill: Some(fill),
        line: Some(Line::none()),
        ..Default::default()
    }
}

pub fn linear(angle: f64, stops: &[(f64, ColorRef)]) -> Fill {
    Fill::Gradient(Gradient {
        stops: stops.iter().map(|(pos, color)| GradientStop { pos: *pos, color: color.clone() }).collect(),
        shape: GradientShape::Linear { angle, scaled: false },
        flip: None,
        rotate_with_shape: true,
        tile: [0.0; 4],
    })
}

/// A soft round glow: `c` at the centre fading to nothing at the edge.
pub fn glow(c: ColorRef, percent: f64) -> Fill {
    Fill::Gradient(Gradient {
        stops: vec![GradientStop { pos: 0.0, color: alpha(c.clone(), percent) }, GradientStop { pos: 1.0, color: alpha(c, 0.0) }],
        shape: GradientShape::Path { path: "circle".into(), focus: [0.5; 4] },
        flip: None,
        rotate_with_shape: true,
        tile: [0.0; 4],
    })
}

/// One paragraph's look.
#[derive(Clone)]
pub struct Style {
    pub size: f64,
    pub color: ColorRef,
    pub bold: bool,
    pub italic: bool,
    /// Use the theme's heading font.
    pub heading: bool,
    pub align: Align,
}

impl Style {
    pub fn new(size: f64, color: ColorRef) -> Self {
        Style { size, color, bold: false, italic: false, heading: false, align: Align::Left }
    }
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
    pub fn italic(mut self) -> Self {
        self.italic = true;
        self
    }
    pub fn heading(mut self) -> Self {
        self.heading = true;
        self
    }
    pub fn center(mut self) -> Self {
        self.align = Align::Center;
        self
    }

    pub fn paragraph(&self, grid: &Grid, text: &str) -> Paragraph {
        let props = RunProps {
            size: Some(grid.pt(self.size)),
            bold: Some(self.bold),
            italic: Some(self.italic),
            fill: Some(Fill::solid(self.color.clone())),
            font: Some(if self.heading { "+mj-lt" } else { "+mn-lt" }.into()),
            ..Default::default()
        };
        let mut p = Paragraph { runs: vec![Run::with(text, props.clone())], end_props: props, ..Default::default() };
        p.props.align = Some(self.align);
        p.props.bullet = Some(Bullet::None);
        p.props.margin_left = Some(0.0);
        p.props.indent = Some(0.0);
        p
    }
}

/// Puts `paragraphs` in `s`, wrapped, shrinking when they don't fit, with `inset` points around.
pub fn with_text(mut s: Shape, paragraphs: Vec<Paragraph>, anchor: Anchor, inset: f64) -> Shape {
    let mut body = TextBody { paragraphs, ..Default::default() };
    body.body.wrap = Some(true);
    body.body.autofit = Some(AutoFit::Shrink { font_scale: Some(1.0), line_reduction: 0.0 });
    body.body.anchor = Some(anchor);
    body.body.inset_l = Some(inset);
    body.body.inset_r = Some(inset);
    body.body.inset_t = Some(inset);
    body.body.inset_b = Some(inset);
    s.text = Some(body);
    s
}

/// A box of text with no fill.
pub fn label(rect: Xfrm, paragraphs: Vec<Paragraph>, anchor: Anchor) -> Shape {
    let mut s = with_text(shape("rect", rect, Fill::None), paragraphs, anchor, 0.0);
    s.text_box = true;
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_text_reads_on_every_built_in_theme() {
        for theme in deckcraft_model::theme::builtin_themes() {
            let back = luminance(theme.colors.get(SchemeSlot::Lt1));
            for i in 0..6 {
                let text = luminance(readable(&theme, i).resolve(&theme.colors, None));
                assert!(contrast(back, text) >= 3.0, "{} accent {}", theme.name, i + 1);
            }
        }
    }
}
