//! Each template's art, drawn on the master's layouts so that slides added later match. Our own
//! shapes only; colours are theme slots.

use deckcraft_color::SchemeSlot;
use deckcraft_model::text::Align;
use deckcraft_model::{Background, Fill, LayoutType, PhType, Presentation, Shape, ShapeId};

use super::draw::{Grid, accent, alpha, glow, linear, path, shape, slot, solid, tint};
use crate::cmd::NO_ID_SPACE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    Aurora,
    Citrus,
    Coast,
    Bauhaus,
    Editorial,
    Botanical,
    Sunset,
    Blueprint,
    Candy,
    Boardroom,
}

/// What a layout is for: the cover and closing, a section break, or a slide with content.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Hero,
    Divider,
    Content,
}

struct Look {
    background: Fill,
    /// The colour of the layout's own title and text; `None` keeps the theme's.
    ink: Option<SchemeSlot>,
    shapes: Vec<Shape>,
}

/// A leaf, pointing right, on a 100×100 canvas.
const LEAF: &str = "M 0 50 C 22 0 70 -6 100 50 C 70 106 22 100 0 50 Z";
/// A wave filling the bottom of a 960×100 canvas.
const WAVE: &str = "M 0 40 C 180 -10 300 90 500 55 C 700 20 820 10 960 45 L 960 100 L 0 100 Z";
const WAVE_B: &str = "M 0 60 C 200 100 360 0 560 30 C 760 60 860 80 960 40 L 960 100 L 0 100 Z";

fn leaf(g: &Grid, x: f64, y: f64, w: f64, h: f64, angle: f64, fill: Fill) -> Shape {
    let mut s = path(g.rect(x, y, w, h), 100.0, 100.0, LEAF, fill);
    if let Some(r) = s.xfrm.as_mut() {
        r.rot = angle;
    }
    s
}

fn dot(g: &Grid, cx: f64, cy: f64, r: f64, fill: Fill) -> Shape {
    shape("ellipse", g.rect(cx - r, cy - r, r * 2.0, r * 2.0), fill)
}

fn block(g: &Grid, x: f64, y: f64, w: f64, h: f64, fill: Fill) -> Shape {
    shape("rect", g.rect(x, y, w, h), fill)
}

fn pill(g: &Grid, x: f64, y: f64, w: f64, h: f64, fill: Fill) -> Shape {
    shape("roundRect", g.rect(x, y, w, h), fill)
}

fn waves(g: &Grid, top: f64, height: f64, colors: [Fill; 3]) -> Vec<Shape> {
    let [a, b, c] = colors;
    vec![
        path(g.rect(0.0, top, 960.0, height), 960.0, 100.0, WAVE, a),
        path(g.rect(0.0, top + height * 0.25, 960.0, height * 0.75), 960.0, 100.0, WAVE_B, b),
        path(g.rect(0.0, top + height * 0.55, 960.0, height * 0.45), 960.0, 100.0, WAVE, c),
    ]
}

fn grid_lines(g: &Grid) -> Vec<Shape> {
    let line = || solid(alpha(slot(SchemeSlot::Accent6), 22.0));
    let mut v: Vec<Shape> = (1..24).map(|i| block(g, f64::from(i) * 40.0, 0.0, 1.0, 540.0, line())).collect();
    v.extend((1..14).map(|i| block(g, 0.0, f64::from(i) * 40.0, 960.0, 1.0, line())));
    // Corner ticks
    for (x, y, w, h) in [(18.0, 18.0, 34.0, 4.0), (18.0, 18.0, 4.0, 34.0), (908.0, 518.0, 34.0, 4.0), (938.0, 488.0, 4.0, 34.0)] {
        v.push(block(g, x, y, w, h, accent(0)));
    }
    v
}

fn look(art: Art, role: Role, g: &Grid) -> Look {
    use Role::{Content, Divider, Hero};
    use SchemeSlot::{Accent1, Accent2, Accent3, Accent4, Dk1, Dk2, Lt1};
    let paper = solid(slot(Lt1));
    match (art, role) {
        (Art::Aurora, Hero | Divider) => Look {
            background: paper,
            ink: None,
            shapes: vec![
                dot(g, 830.0, 70.0, 270.0, glow(slot(Accent1), 85.0)),
                dot(g, 880.0, 450.0, 220.0, glow(slot(Accent2), 60.0)),
                dot(g, 620.0, 520.0, 190.0, glow(slot(Accent3), 55.0)),
                pill(g, 62.0, 500.0, 120.0, 8.0, accent(3)),
            ],
        },
        (Art::Aurora, Content) => Look {
            background: paper,
            ink: None,
            shapes: vec![
                dot(g, 950.0, 0.0, 190.0, glow(slot(Accent1), 55.0)),
                dot(g, 0.0, 540.0, 170.0, glow(slot(Accent2), 35.0)),
                pill(g, 62.0, 132.0, 70.0, 6.0, accent(3)),
            ],
        },
        (Art::Citrus, Hero) => Look {
            background: paper,
            ink: None,
            shapes: vec![
                dot(g, 880.0, 90.0, 220.0, accent(0)),
                dot(g, 760.0, 540.0, 180.0, accent(3)),
                dot(g, 938.0, 420.0, 110.0, accent(1)),
                dot(g, 640.0, 80.0, 34.0, accent(2)),
                dot(g, 690.0, 330.0, 16.0, accent(4)),
            ],
        },
        (Art::Citrus, Divider) => Look {
            background: solid(slot(Accent1)),
            ink: Some(Lt1),
            shapes: vec![dot(g, 900.0, 60.0, 190.0, accent(3)), dot(g, 960.0, 500.0, 130.0, accent(1)), dot(g, 690.0, 540.0, 70.0, accent(2))],
        },
        (Art::Citrus, Content) => Look {
            background: paper,
            ink: None,
            shapes: vec![
                dot(g, 958.0, 0.0, 74.0, accent(0)),
                dot(g, 888.0, 14.0, 24.0, accent(3)),
                dot(g, 0.0, 540.0, 52.0, accent(1)),
                pill(g, 62.0, 130.0, 90.0, 8.0, accent(2)),
            ],
        },
        (Art::Coast, Hero) => {
            let mut shapes = vec![dot(g, 800.0, 120.0, 62.0, accent(2))];
            shapes.extend(waves(g, 330.0, 210.0, [accent(0), accent(1), solid(slot(SchemeSlot::Lt2))]));
            Look { background: solid(slot(Dk2)), ink: Some(Lt1), shapes }
        }
        (Art::Coast, Divider) => {
            let mut shapes = waves(g, 400.0, 140.0, [tint(1, 60.0), accent(1), solid(slot(Dk2))]);
            shapes.push(dot(g, 860.0, 100.0, 46.0, accent(3)));
            Look { background: solid(slot(Accent1)), ink: Some(Lt1), shapes }
        }
        (Art::Coast, Content) => Look { background: paper, ink: None, shapes: waves(g, 496.0, 44.0, [tint(0, 35.0), tint(1, 55.0), accent(0)]) },
        (Art::Bauhaus, Hero) => Look {
            background: paper,
            ink: None,
            shapes: vec![
                block(g, 640.0, 0.0, 320.0, 270.0, accent(0)),
                dot(g, 810.0, 405.0, 135.0, accent(1)),
                shape("triangle", g.rect(520.0, 300.0, 170.0, 240.0), accent(2)),
                block(g, 640.0, 270.0, 36.0, 270.0, accent(3)),
                block(g, 62.0, 462.0, 180.0, 22.0, accent(2)),
            ],
        },
        (Art::Bauhaus, Divider) => Look {
            background: solid(slot(Accent2)),
            ink: Some(Lt1),
            shapes: vec![
                dot(g, 850.0, 110.0, 80.0, accent(2)),
                block(g, 780.0, 400.0, 180.0, 140.0, accent(0)),
                shape("triangle", g.rect(640.0, 420.0, 110.0, 120.0), solid(slot(Lt1))),
            ],
        },
        (Art::Bauhaus, Content) => Look {
            background: paper,
            ink: None,
            shapes: vec![
                block(g, 0.0, 0.0, 22.0, 200.0, accent(0)),
                block(g, 0.0, 200.0, 22.0, 170.0, accent(1)),
                block(g, 0.0, 370.0, 22.0, 170.0, accent(2)),
                dot(g, 926.0, 34.0, 16.0, accent(0)),
                block(g, 62.0, 130.0, 100.0, 9.0, accent(3)),
            ],
        },
        (Art::Editorial, Hero) => Look {
            background: paper,
            ink: None,
            shapes: vec![
                block(g, 660.0, 0.0, 300.0, 540.0, accent(0)),
                block(g, 660.0, 350.0, 300.0, 190.0, accent(2)),
                dot(g, 810.0, 180.0, 90.0, accent(1)),
                block(g, 62.0, 96.0, 520.0, 2.0, solid(slot(Dk1))),
                block(g, 62.0, 470.0, 520.0, 2.0, solid(slot(Dk1))),
            ],
        },
        (Art::Editorial, Divider) => Look {
            background: solid(slot(Accent1)),
            ink: Some(Lt1),
            shapes: vec![block(g, 880.0, 0.0, 80.0, 540.0, accent(2)), block(g, 66.0, 112.0, 200.0, 3.0, solid(slot(Lt1)))],
        },
        (Art::Editorial, Content) => Look {
            background: paper,
            ink: None,
            shapes: vec![
                block(g, 0.0, 0.0, 20.0, 540.0, accent(0)),
                block(g, 920.0, 0.0, 40.0, 40.0, accent(2)),
                block(g, 62.0, 134.0, 836.0, 2.0, solid(alpha(slot(Dk1), 40.0))),
            ],
        },
        (Art::Botanical, Hero) => Look {
            background: solid(slot(Dk2)),
            ink: Some(Lt1),
            shapes: vec![
                leaf(g, 620.0, -30.0, 420.0, 210.0, 35.0, accent(0)),
                leaf(g, 700.0, 180.0, 340.0, 170.0, 160.0, accent(3)),
                leaf(g, 560.0, 370.0, 380.0, 180.0, 330.0, accent(1)),
                leaf(g, 800.0, 380.0, 220.0, 110.0, 250.0, accent(2)),
            ],
        },
        (Art::Botanical, Divider) => Look {
            background: solid(slot(Accent1)),
            ink: Some(Lt1),
            shapes: vec![leaf(g, 720.0, -20.0, 320.0, 160.0, 25.0, accent(3)), leaf(g, 760.0, 390.0, 280.0, 140.0, 200.0, accent(1))],
        },
        (Art::Botanical, Content) => Look {
            background: paper,
            ink: None,
            shapes: vec![
                leaf(g, 866.0, -16.0, 120.0, 60.0, 30.0, accent(0)),
                leaf(g, 828.0, -26.0, 90.0, 45.0, 75.0, accent(3)),
                leaf(g, -30.0, 500.0, 110.0, 55.0, 330.0, accent(1)),
                pill(g, 62.0, 130.0, 80.0, 6.0, accent(1)),
            ],
        },
        (Art::Sunset, Hero | Divider) => {
            let sky = linear(90.0, &[(0.0, slot(Dk2)), (0.55, slot(Accent1)), (1.0, slot(Accent2))]);
            let mut shapes = vec![dot(g, 770.0, 540.0, if role == Hero { 190.0 } else { 120.0 }, solid(slot(Accent4)))];
            for (y, h) in [(470.0, 6.0), (492.0, 9.0), (516.0, 13.0)] {
                shapes.push(block(g, 560.0, y, 400.0, h, solid(alpha(slot(Accent2), 90.0))));
            }
            Look { background: sky, ink: Some(Lt1), shapes }
        }
        (Art::Sunset, Content) => Look {
            background: paper,
            ink: None,
            shapes: vec![
                block(g, 0.0, 0.0, 960.0, 14.0, linear(0.0, &[(0.0, slot(Dk2)), (0.5, slot(Accent1)), (1.0, slot(Accent2))])),
                dot(g, 930.0, 540.0, 40.0, accent(3)),
                pill(g, 62.0, 130.0, 90.0, 6.0, accent(1)),
            ],
        },
        (Art::Blueprint, _) => {
            let mut shapes = grid_lines(g);
            if role != Content {
                shapes.push(block(g, 62.0, 470.0, 220.0, 8.0, accent(1)));
                shapes.push(shape("donut", g.rect(690.0, 130.0, 210.0, 210.0), tint(0, 55.0)));
                shapes.push(dot(g, 795.0, 235.0, 26.0, accent(1)));
            }
            Look { background: paper, ink: None, shapes }
        }
        (Art::Candy, Hero) => Look {
            background: paper,
            ink: None,
            shapes: vec![
                pill(g, 650.0, 50.0, 260.0, 180.0, accent(1)),
                pill(g, 730.0, 260.0, 200.0, 190.0, accent(2)),
                pill(g, 600.0, 300.0, 110.0, 110.0, accent(4)),
                dot(g, 610.0, 130.0, 30.0, accent(3)),
                dot(g, 690.0, 480.0, 22.0, accent(0)),
                pill(g, 62.0, 462.0, 190.0, 30.0, accent(3)),
            ],
        },
        (Art::Candy, Divider) => Look {
            background: solid(slot(Accent1)),
            ink: Some(Lt1),
            shapes: vec![
                pill(g, 760.0, 40.0, 160.0, 120.0, accent(1)),
                pill(g, 830.0, 190.0, 110.0, 110.0, accent(4)),
                pill(g, 690.0, 420.0, 220.0, 90.0, accent(3)),
                dot(g, 690.0, 100.0, 26.0, accent(2)),
            ],
        },
        (Art::Candy, Content) => Look {
            background: paper,
            ink: None,
            shapes: vec![
                dot(g, 916.0, 30.0, 16.0, accent(1)),
                dot(g, 874.0, 30.0, 11.0, accent(2)),
                dot(g, 842.0, 30.0, 7.0, accent(3)),
                pill(g, -30.0, 506.0, 130.0, 50.0, accent(4)),
                pill(g, 62.0, 128.0, 110.0, 12.0, accent(3)),
            ],
        },
        (Art::Boardroom, Hero) => Look {
            background: paper,
            ink: None,
            shapes: vec![
                block(g, 660.0, 0.0, 300.0, 540.0, accent(0)),
                pill(g, 704.0, 330.0, 58.0, 130.0, accent(1)),
                pill(g, 782.0, 260.0, 58.0, 200.0, accent(2)),
                pill(g, 860.0, 160.0, 58.0, 300.0, accent(3)),
                block(g, 62.0, 462.0, 120.0, 8.0, accent(1)),
            ],
        },
        (Art::Boardroom, Divider) => Look {
            background: solid(slot(Accent1)),
            ink: Some(Lt1),
            shapes: vec![
                block(g, 0.0, 480.0, 320.0, 60.0, accent(1)),
                block(g, 320.0, 480.0, 320.0, 60.0, accent(2)),
                block(g, 640.0, 480.0, 320.0, 60.0, accent(3)),
            ],
        },
        (Art::Boardroom, Content) => Look {
            background: paper,
            ink: None,
            shapes: vec![
                block(g, 0.0, 0.0, 24.0, 540.0, accent(0)),
                block(g, 62.0, 130.0, 60.0, 8.0, accent(1)),
                block(g, 122.0, 130.0, 30.0, 8.0, accent(2)),
                block(g, 920.0, 0.0, 40.0, 14.0, accent(3)),
            ],
        },
    }
}

fn color_text(s: &mut Shape, ink: SchemeSlot) {
    if let Some(text) = s.text.as_mut() {
        for level in text.list_style.levels.iter_mut().flatten() {
            level.run.fill = Some(solid(slot(ink)));
        }
        if text.list_style.levels.first().is_none_or(Option::is_none) {
            let mut level = deckcraft_model::text::LevelStyle::default();
            level.run.fill = Some(solid(slot(ink)));
            text.list_style.set(0, level);
        }
    }
}

/// Moves the cover's title and subtitle to the left, clear of the art.
fn place_cover(g: &Grid, s: &mut Shape) {
    let rect = match s.ph_type() {
        Some(PhType::CtrTitle) => g.rect(62.0, 110.0, 540.0, 200.0),
        Some(PhType::SubTitle) => g.rect(62.0, 322.0, 500.0, 90.0),
        _ => return,
    };
    s.xfrm = Some(rect);
    if let Some(text) = s.text.as_mut() {
        for level in text.list_style.levels.iter_mut().flatten() {
            level.para.align = Some(Align::Left);
        }
    }
}

/// Draws `art` on every layout of the first master.
pub fn apply(doc: &mut Presentation, art: Art) -> Result<(), String> {
    let grid = Grid::new(doc.slide_size);
    let Some(master) = doc.masters.first() else { return Err("the presentation has no master".into()) };
    let kinds: Vec<LayoutType> = master.layouts.iter().map(|l| l.kind).collect();
    for (index, kind) in kinds.into_iter().enumerate() {
        let role = match kind {
            LayoutType::Title => Role::Hero,
            LayoutType::SectionHeader => Role::Divider,
            _ => Role::Content,
        };
        let mut drawn = look(art, role, &grid);
        if kind == LayoutType::Blank {
            // No title, so no rule under one
            drawn.shapes.retain(|s| !s.xfrm.is_some_and(|r| r.y >= grid.rect(0.0, 125.0, 0.0, 0.0).y && r.y <= grid.rect(0.0, 140.0, 0.0, 0.0).y));
        }
        for s in &mut drawn.shapes {
            s.id = ShapeId(doc.alloc_id().ok_or(NO_ID_SPACE)?);
            s.name = format!("Art {}", s.id.0);
            s.decorative = true;
        }
        let Some(master) = doc.masters.first_mut() else { break };
        let master = std::sync::Arc::make_mut(master);
        let Some(layout) = master.layouts.get_mut(index) else { continue };
        layout.background = Some(Background::Fill { fill: drawn.background });
        for s in &mut layout.shapes {
            if role == Role::Hero {
                place_cover(&grid, s);
            }
            if let Some(ink) = drawn.ink {
                color_text(s, ink);
            }
        }
        drawn.shapes.append(&mut layout.shapes);
        layout.shapes = drawn.shapes;
    }
    Ok(())
}
