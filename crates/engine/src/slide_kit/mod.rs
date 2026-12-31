//! The slide kit: whole designed slides from a kind and its content. Templates are written with
//! it and `slide.design` adds slides with it, so both look alike.

pub mod art;
pub mod draw;
pub mod spec;

use std::sync::Arc;

use deckcraft_color::SchemeSlot;
use deckcraft_model::chart::Series;
use deckcraft_model::text::{Anchor, AutoFit, Paragraph, TextBody};
use deckcraft_model::{Chart, PhType, Presentation, Shape, ShapeId, ShapeKind, Slide, Table, Theme, defaults};

use self::draw::{Grid, Style, accent_slot, label, on, readable, shape, slot, tint, with_text};
pub use self::spec::{Item, KINDS, Kind, SlideSpec};
use crate::cmd::{NO_ID_SPACE, slide::find_layout};

/// What the drawing functions need to know about the deck.
struct Ctx {
    grid: Grid,
    theme: Theme,
}

impl Ctx {
    fn style(&self, size: f64) -> Style {
        Style::new(size, slot(SchemeSlot::Tx1))
    }
    fn colored(&self, size: f64, i: usize) -> Style {
        Style::new(size, readable(&self.theme, i))
    }
    /// A style for text on a solid accent `i`.
    fn on_accent(&self, size: f64, i: usize) -> Style {
        Style::new(size, on(&self.theme, accent_slot(i)))
    }
    fn p(&self, style: &Style, text: &str) -> Paragraph {
        style.paragraph(&self.grid, text)
    }
}

fn layout_name(spec: &SlideSpec) -> &'static str {
    match spec.kind {
        Kind::Cover | Kind::Closing => "title",
        Kind::Section => "sectionHeader",
        Kind::Bullets => "titleAndContent",
        Kind::TwoColumn if spec.left.heading.is_empty() && spec.right.heading.is_empty() => "twoContent",
        Kind::TwoColumn | Kind::Comparison => "comparison",
        Kind::Picture => "pictureWithCaption",
        Kind::Quote if spec.title.as_deref().unwrap_or("").is_empty() => "blank",
        _ => "titleOnly",
    }
}

fn outline(items: &[String]) -> TextBody {
    let mut body = TextBody::from_text(&items.join("\n"));
    for p in &mut body.paragraphs {
        crate::cmd::text::apply_leading_tabs(p);
    }
    body.body.autofit = Some(AutoFit::Shrink { font_scale: Some(1.0), line_reduction: 0.0 });
    body
}

/// The slide's text placeholders other than the title, in the layout's order.
fn bodies(slide: &mut Slide) -> impl Iterator<Item = &mut Shape> {
    slide.shapes.iter_mut().filter(|sh| sh.ph_type().is_some_and(|k| !k.is_title() && k != PhType::Picture))
}

fn fill_placeholders(slide: &mut Slide, spec: &SlideSpec) {
    if let Some(title) = spec.title.as_deref().filter(|t| !t.is_empty())
        && let Some(sh) = slide.shapes.iter_mut().find(|sh| sh.ph_type().is_some_and(|k| k.is_title()))
    {
        sh.text = Some(TextBody::from_text(title));
    }
    let lines = |items: &[Item]| -> Vec<String> {
        items.iter().map(|i| if i.text.is_empty() { i.title.clone() } else { format!("{}: {}", i.title, i.text) }).collect()
    };
    let parts: Vec<TextBody> = match spec.kind {
        Kind::Cover | Kind::Closing | Kind::Section => vec![TextBody::from_text(&spec.subtitle)],
        Kind::Bullets => vec![outline(&lines(&spec.items))],
        Kind::TwoColumn | Kind::Comparison => {
            let mut v = vec![];
            let headed = layout_name(spec) == "comparison";
            for col in [&spec.left, &spec.right] {
                if headed {
                    v.push(TextBody::from_text(&col.heading));
                }
                v.push(outline(&col.items));
            }
            v
        }
        Kind::Picture => {
            let words = if spec.takeaway.is_empty() { &spec.subtitle } else { &spec.takeaway };
            vec![TextBody::from_text(words)]
        }
        _ => vec![],
    };
    for (sh, text) in bodies(slide).zip(parts) {
        if !text.is_empty() {
            sh.text = Some(text);
        }
    }
}

fn agenda(c: &Ctx, items: &[Item]) -> Vec<Shape> {
    let g = c.grid;
    let columns = if items.len() > 5 { 2 } else { 1 };
    let rows = items.len().div_ceil(columns);
    let step = (343.0 / rows as f64).min(70.0);
    let width = if columns == 2 { 410.0 } else { 700.0 };
    let mut out = vec![];
    for (i, it) in items.iter().enumerate() {
        let (col, row) = (i / rows, i % rows);
        let x = 60.0 + col as f64 * 430.0;
        let y = 156.0 + row as f64 * step;
        let side = (step - 12.0).min(48.0);
        let chip = shape("roundRect", g.rect(x, y, side, side), draw::accent(i));
        let number = c.on_accent(20.0, i).bold().heading().center();
        out.push(with_text(chip, vec![c.p(&number, &(i + 1).to_string())], Anchor::Middle, 0.0));
        let mut ps = vec![c.p(&c.style(26.0), it.title.trim())];
        if !it.text.is_empty() {
            ps.push(c.p(&c.style(16.0), &it.text));
        }
        out.push(label(g.rect(x + side + 18.0, y - 2.0, width - side - 18.0, side + 4.0), ps, Anchor::Middle));
    }
    out
}

fn cards(c: &Ctx, items: &[Item]) -> Vec<Shape> {
    let g = c.grid;
    let n = items.len() as f64;
    let width = (840.0 - (n - 1.0) * 20.0) / n;
    let mut out = vec![];
    for (i, it) in items.iter().enumerate() {
        let x = 60.0 + i as f64 * (width + 20.0);
        let back = shape("rect", g.rect(x, 184.0, width, 264.0), tint(i, 14.0));
        let ps = vec![c.p(&c.style(28.0).bold().heading(), it.title.trim()), c.p(&c.style(10.0), ""), c.p(&c.style(22.0), &it.text)];
        out.push(with_text(back, ps, Anchor::Top, g.pt(18.0)));
        out.push(shape("rect", g.rect(x, 176.0, width, 10.0), draw::accent(i)));
    }
    out
}

fn stats(c: &Ctx, items: &[Item]) -> Vec<Shape> {
    let g = c.grid;
    let n = items.len() as f64;
    let width = (840.0 - (n - 1.0) * 24.0) / n;
    let longest = items.iter().map(|i| i.title.chars().count()).max().unwrap_or(1).max(1);
    // A heading font's digits run near 0.65 of the size wide
    let size = (width / (longest as f64 * 0.65)).clamp(28.0, 96.0);
    let mut out = vec![];
    for (i, it) in items.iter().enumerate() {
        let x = 60.0 + i as f64 * (width + 24.0);
        let value = c.colored(size, i).bold().heading().center();
        out.push(label(g.rect(x, 180.0, width, 130.0), vec![c.p(&value, it.title.trim())], Anchor::Bottom));
        out.push(shape("rect", g.rect(x + width / 2.0 - 30.0, 322.0, 60.0, 8.0), draw::accent(i)));
        out.push(label(g.rect(x, 344.0, width, 100.0), vec![c.p(&c.style(20.0).center(), &it.text)], Anchor::Top));
    }
    out
}

fn quote(c: &Ctx, spec: &SlideSpec) -> Vec<Shape> {
    let g = c.grid;
    let len = spec.quote.chars().count();
    let size = if len < 90 {
        40.0
    } else if len < 200 {
        30.0
    } else {
        22.0
    };
    let top = if spec.title.as_deref().unwrap_or("").is_empty() { 110.0 } else { 160.0 };
    let mut out = vec![
        label(g.rect(70.0, top - 60.0, 140.0, 150.0), vec![c.p(&c.colored(150.0, 0).bold().heading(), "\u{201c}")], Anchor::Top),
        label(g.rect(150.0, top + 20.0, 680.0, 390.0 - top), vec![c.p(&c.style(size).italic().heading(), &spec.quote)], Anchor::Middle),
        shape("rect", g.rect(150.0, 424.0, 56.0, 6.0), draw::accent(1)),
    ];
    if !spec.attribution.is_empty() {
        out.push(label(g.rect(222.0, 410.0, 600.0, 36.0), vec![c.p(&c.style(18.0).bold(), &spec.attribution)], Anchor::Middle));
    }
    out
}

fn timeline(c: &Ctx, items: &[Item]) -> Vec<Shape> {
    let g = c.grid;
    let step = 840.0 / items.len() as f64;
    let mut out = vec![shape("rect", g.rect(60.0, 278.0, 840.0, 4.0), tint(0, 45.0))];
    for (i, it) in items.iter().enumerate() {
        let x = 60.0 + step * i as f64;
        let mid = x + step / 2.0;
        let date = c.colored(30.0, i).bold().heading().center();
        out.push(label(g.rect(x + 4.0, 180.0, step - 8.0, 70.0), vec![c.p(&date, it.title.trim())], Anchor::Bottom));
        out.push(shape("ellipse", g.rect(mid - 16.0, 264.0, 32.0, 32.0), draw::accent(i)));
        out.push(label(g.rect(x + 6.0, 318.0, step - 12.0, 160.0), vec![c.p(&c.style(21.0).center(), &it.text)], Anchor::Top));
    }
    out
}

fn process(c: &Ctx, items: &[Item]) -> Vec<Shape> {
    let g = c.grid;
    let step = 840.0 / items.len() as f64;
    let mut out = vec![];
    for (i, it) in items.iter().enumerate() {
        let x = 60.0 + step * i as f64;
        let preset = if i == 0 { "homePlate" } else { "chevron" };
        let arrow = shape(preset, g.rect(x, 180.0, step + 8.0, 96.0), draw::accent(i));
        let number = c.on_accent(30.0, i).bold().heading().center();
        out.push(with_text(arrow, vec![c.p(&number, &(i + 1).to_string())], Anchor::Middle, 0.0));
        let ps = vec![c.p(&c.style(24.0).bold().center(), it.title.trim()), c.p(&c.style(19.0).center(), &it.text)];
        out.push(label(g.rect(x + 6.0, 296.0, step - 12.0, 180.0), ps, Anchor::Top));
    }
    out
}

fn chart(c: &Ctx, spec: &SlideSpec) -> Vec<Shape> {
    let g = c.grid;
    let Some(data) = &spec.chart else { return vec![] };
    let mut chart = Chart::sample(data.kind);
    chart.categories = data.categories.clone();
    chart.series = data
        .series
        .iter()
        .map(|(name, values)| Series { name: name.clone(), values: values.iter().copied().map(Some).collect(), ..Default::default() })
        .collect();
    chart.title = None;
    let width = if spec.takeaway.is_empty() { 840.0 } else { 580.0 };
    let mut out = vec![Shape { xfrm: Some(g.rect(60.0, 148.0, width, 336.0)), kind: ShapeKind::Chart(Box::new(chart)), ..Default::default() }];
    if !spec.takeaway.is_empty() {
        let card = shape("roundRect", g.rect(664.0, 180.0, 236.0, 272.0), tint(0, 14.0));
        out.push(with_text(card, vec![c.p(&c.style(22.0).heading(), &spec.takeaway)], Anchor::Middle, g.pt(20.0)));
        out.push(shape("rect", g.rect(684.0, 180.0, 60.0, 8.0), draw::accent(0)));
    }
    out
}

fn table(c: &Ctx, rows: &[Vec<String>]) -> Vec<Shape> {
    let g = c.grid;
    let cols = rows.iter().map(Vec::len).max().unwrap_or(1);
    let height = (330.0 / rows.len().max(1) as f64).min(58.0);
    let rect = g.rect(60.0, 164.0, 840.0, height * rows.len() as f64);
    let mut t = Table::new(rows.len(), cols, rect.w, rect.h / rows.len().max(1) as f64);
    for (r, row) in rows.iter().enumerate() {
        for (k, words) in row.iter().enumerate() {
            if let Some(cell) = t.cell_mut(r, k) {
                let mut body = TextBody::from_text(words);
                for p in &mut body.paragraphs {
                    for run in &mut p.runs {
                        run.props.size = Some(g.pt(19.0));
                    }
                }
                cell.text = body;
            }
        }
    }
    vec![Shape { xfrm: Some(rect), kind: ShapeKind::Table(t), ..Default::default() }]
}

/// Tinted panels behind the two columns' placeholders.
fn column_panels(c: &Ctx) -> Vec<Shape> {
    let g = c.grid;
    [(60.0, 0), (488.0, 1)]
        .into_iter()
        .flat_map(|(x, i)| {
            [shape("rect", g.rect(x, 154.0, 412.0, 330.0), tint(i, 12.0)), shape("rect", g.rect(x, 146.0, 412.0, 8.0), draw::accent(i))]
        })
        .collect()
}

/// Where a picture slide's picture goes on the design grid.
const PICTURE: [f64; 4] = [392.0, 156.0, 508.0, 324.0];

/// A quiet stand-in behind the picture placeholder, so an empty one still looks designed.
fn picture_panel(c: &Ctx) -> Vec<Shape> {
    let g = c.grid;
    let [x, y, w, h] = PICTURE;
    vec![
        shape("rect", g.rect(x, y, w, h), tint(0, 12.0)),
        shape("ellipse", g.rect(x + 330.0, y + 56.0, 64.0, 64.0), tint(2, 60.0)),
        shape("triangle", g.rect(x + 70.0, y + 150.0, 230.0, h - 150.0), tint(0, 35.0)),
        shape("triangle", g.rect(x + 220.0, y + 200.0, 200.0, h - 200.0), tint(1, 45.0)),
    ]
}

/// Puts the placeholders of columns and picture slides where their art expects them.
fn place(c: &Ctx, slide: &mut Slide, kind: Kind) {
    let g = c.grid;
    match kind {
        Kind::TwoColumn | Kind::Comparison => {
            let headed = slide.shapes.iter().filter(|sh| sh.ph_type().is_some_and(|k| !k.is_title())).count() > 2;
            for (i, sh) in bodies(slide).enumerate() {
                let (column, part) = if headed { (i / 2, i % 2) } else { (i, 1) };
                let x = 72.0 + column as f64 * 428.0;
                sh.xfrm = Some(match (headed, part) {
                    (true, 0) => g.rect(x, 162.0, 388.0, 52.0),
                    (true, _) => g.rect(x, 218.0, 388.0, 258.0),
                    (false, _) => g.rect(x, 170.0, 388.0, 306.0),
                });
            }
        }
        Kind::Picture => {
            let [x, y, w, h] = PICTURE;
            for sh in &mut slide.shapes {
                let (rect, size, anchor) = match sh.ph_type() {
                    Some(k) if k.is_title() => (g.rect(60.0, 29.0, 840.0, 104.0), Some(44.0), Anchor::Middle),
                    Some(PhType::Picture) => (g.rect(x, y, w, h), None, Anchor::Middle),
                    Some(_) => (g.rect(60.0, y, 300.0, h), Some(22.0), Anchor::Top),
                    None => continue,
                };
                sh.xfrm = Some(rect);
                if let (Some(size), Some(text)) = (size, sh.text.as_mut()) {
                    text.body.anchor = Some(anchor);
                    for run in text.paragraphs.iter_mut().flat_map(|p| p.runs.iter_mut()) {
                        run.props.size = Some(g.pt(size));
                    }
                }
            }
        }
        _ => {}
    }
}

/// The shapes a kind draws besides its placeholders: those behind them, then those over.
fn extras(c: &Ctx, spec: &SlideSpec) -> (Vec<Shape>, Vec<Shape>) {
    match spec.kind {
        Kind::TwoColumn | Kind::Comparison => (column_panels(c), vec![]),
        Kind::Picture => (picture_panel(c), vec![]),
        Kind::Agenda => (vec![], agenda(c, &spec.items)),
        Kind::Cards => (vec![], cards(c, &spec.items)),
        Kind::Stats => (vec![], stats(c, &spec.items)),
        Kind::Quote => (vec![], quote(c, spec)),
        Kind::Timeline => (vec![], timeline(c, &spec.items)),
        Kind::Process => (vec![], process(c, &spec.items)),
        Kind::Chart => (vec![], chart(c, spec)),
        Kind::Table => (vec![], table(c, &spec.table)),
        _ => (vec![], vec![]),
    }
}

fn give_ids(doc: &mut Presentation, shapes: &mut [Shape]) -> Result<(), String> {
    for sh in shapes {
        sh.id = ShapeId(doc.alloc_id().ok_or(NO_ID_SPACE)?);
        if sh.name.is_empty() {
            let base = match &sh.kind {
                ShapeKind::Chart(_) => "Chart",
                ShapeKind::Table(_) => "Table",
                _ if sh.text.as_ref().is_some_and(|t| !t.is_empty()) => "Text",
                _ => "Shape",
            };
            sh.name = format!("{base} {}", sh.id.0);
        }
    }
    Ok(())
}

/// A slide for `spec` on master `master` of `doc`. The caller puts it in the deck.
pub fn build(doc: &mut Presentation, master: usize, spec: &SlideSpec) -> Result<Slide, String> {
    let theme = doc.masters.get(master).or(doc.masters.first()).ok_or("the presentation has no master")?.theme.clone();
    let name = layout_name(spec);
    let key = serde_json::Value::String(name.into());
    let layout = find_layout(doc, &key, master)
        .or_else(|| find_layout(doc, &serde_json::Value::String("titleOnly".into()), master))
        .or_else(|| doc.masters.get(master).and_then(|m| m.layouts.first()).map(|l| l.id))
        .ok_or("the presentation has no layout")?;
    let mut slide = defaults::new_slide(doc, layout).ok_or(NO_ID_SPACE)?;
    fill_placeholders(&mut slide, spec);
    let ctx = Ctx { grid: Grid::new(doc.slide_size), theme };
    place(&ctx, &mut slide, spec.kind);
    let (mut behind, mut over) = extras(&ctx, spec);
    give_ids(doc, &mut behind)?;
    give_ids(doc, &mut over)?;
    behind.append(&mut slide.shapes);
    behind.append(&mut over);
    slide.shapes = behind;
    if let Some(notes) = &spec.notes
        && !notes.is_empty()
    {
        slide.notes = TextBody::from_text(notes);
    }
    Ok(slide)
}

/// What a redesign carries over from the old slide: pictures, media and other things the kit
/// does not draw.
fn kept(sh: &Shape) -> bool {
    matches!(sh.kind, ShapeKind::Picture { .. } | ShapeKind::Media(_) | ShapeKind::Model3d { .. } | ShapeKind::Opaque { .. })
}

/// Gives a picture carried over to a picture slide the place of its empty placeholder.
fn take_picture(slide: &mut Slide) {
    let Some(rect) = slide.shapes.iter().find(|sh| sh.ph_type() == Some(PhType::Picture)).and_then(|sh| sh.xfrm) else { return };
    let Some(picture) = slide.shapes.iter_mut().find(|sh| matches!(sh.kind, ShapeKind::Picture { .. })) else { return };
    picture.xfrm = Some(rect);
    let id = picture.id;
    slide.shapes.retain(|sh| sh.id == id || sh.ph_type() != Some(PhType::Picture));
}

/// Redraws slide `index` as `spec`, keeping its identity, notes, transition, pictures and media.
/// Returns the names of the shapes that are gone.
pub fn redesign(doc: &mut Presentation, index: usize, spec: &SlideSpec) -> Result<Vec<String>, String> {
    let old = doc.slides.get(index).ok_or("no such slide")?.as_ref().clone();
    let master = doc.masters.iter().position(|m| m.layout(old.layout).is_some()).unwrap_or(0);
    let mut spec = spec.clone();
    if spec.title.is_none() {
        let title = old.title();
        spec.title = (!title.is_empty()).then_some(title);
    }
    let mut slide = build(doc, master, &spec)?;
    slide.id = old.id;
    slide.name = old.name.clone();
    slide.hidden = old.hidden;
    slide.transition = old.transition.clone();
    slide.comments = old.comments.clone();
    slide.tags = old.tags.clone();
    if spec.notes.is_none() {
        slide.notes = old.notes.clone();
        slide.has_notes_slide = old.has_notes_slide;
    }
    let mut removed = vec![];
    for sh in &old.shapes {
        if kept(sh) {
            slide.shapes.push(sh.clone());
        } else if sh.ph.is_none() {
            removed.push(sh.name.clone());
        }
    }
    if spec.kind == Kind::Picture {
        take_picture(&mut slide);
    }
    let here: Vec<ShapeId> = slide.shapes.iter().map(|s| s.id).collect();
    slide.animations = old.animations.iter().filter(|a| here.contains(&a.shape)).cloned().collect();
    if let Some(s) = doc.slides.get_mut(index) {
        *s = Arc::new(slide);
    }
    Ok(removed)
}

#[cfg(test)]
mod tests;
