//! Designed slides: `slide.design`, `slide.revise` and `deck.apply`.

use std::sync::Arc;

use deckcraft_model::style::PictureFill;
use deckcraft_model::text::{AutoFit, Paragraph, Run, TextBody};
use deckcraft_model::{MediaClip, PhType, Presentation, Shape, ShapeId, ShapeKind, SlideId, Xfrm};
use serde_json::{Value, json};

use super::{CommandSpec, bad, bool_param, cmd, has_doc, has_slide, opt_usize_param, str_param, usize_param};
use crate::slide_kit::{self, SlideSpec};
use crate::{Result, Selection, Session, Target};

/// The most operations one `deck.apply` takes.
const MAX_OPS: usize = 300;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "slide.design",
            "Designed Slide",
            [],
            None,
            "{kind: cover|agenda|section|bullets|two-column|comparison|cards|stats|quote|timeline|process|chart|table|picture|closing, title?: text, subtitle?: text, items?: [text | {title, text}], left?: {heading, items}, right?: {heading, items}, quote?: text, attribution?: text, takeaway?: text, chart?: {type, categories, series: [{name, values}]}, table?: [[text]], notes?: text, at?: index, check?: bool (only say whether it could be drawn)} → {index, id}",
            has_doc,
            design
        ),
        cmd!(
            "slide.revise",
            "Revise Slide",
            [],
            None,
            "{index?, kind?: redraw as this kind (takes the content keys of slide.design; pictures, media, transition and notes are kept), texts?: [{id, text, cell?: [r, c]} | {id, chart: {title?, categories?: [text], series?: [name]}}] (reword boxes, cells and chart labels, keeping their look), title?: text, notes?: text, check?: bool (only say whether it could be done)} → {index, removed?: [name]}",
            has_slide,
            revise
        ),
        cmd!(
            "deck.apply",
            "Change Presentation",
            [],
            None,
            "{ops: [{op: add|revise|delete|move|hide|notes, slide?: index before any change, after?: index to add after, to?: index to move to, hidden?: bool, notes?: text (add and revise also take the content keys of slide.design and slide.revise)}] (one undo step; all or nothing)} → {slides}",
            has_doc,
            apply
        ),
        cmd!(
            "slide.picture",
            "Place Picture",
            [],
            None,
            "{data: base64 (PNG or JPEG), name?, alt?, replace?: id of a picture to take the place of, background?: bool} — else it fills an empty picture placeholder, or is put in the middle → {id?}",
            has_slide,
            picture
        ),
        cmd!(
            "slide.music",
            "Background Music",
            [],
            None,
            "{data: base64 (MP3 or WAV), name?, all?: bool (from the first slide, else from this one), volume?: 0..1} — plays by itself, loops, goes on across slides and shows no icon → {id, slide}",
            has_slide,
            music
        ),
    ]
}

fn master_of(doc: &Presentation, index: usize) -> usize {
    doc.slides.get(index).and_then(|s| doc.masters.iter().position(|m| m.layout(s.layout).is_some())).unwrap_or(0)
}

/// Puts a designed slide at `at`, in the section of the slide before it.
fn insert(doc: &mut Presentation, master: usize, at: usize, p: &Value, cmd: &str) -> Result<SlideId> {
    let spec = SlideSpec::parse(p).map_err(|e| bad(cmd, e))?;
    let slide = slide_kit::build(doc, master, &spec).map_err(|e| bad(cmd, e))?;
    let id = slide.id;
    let at = at.min(doc.slides.len());
    let before = at.checked_sub(1).and_then(|i| doc.slides.get(i)).map(|s| s.id);
    doc.slides.insert(at, Arc::new(slide));
    let section = before.and_then(|b| doc.section_of(b));
    match section.and_then(|i| doc.sections.get_mut(i)) {
        Some(sec) => {
            let pos = before.and_then(|b| sec.slides.iter().position(|x| *x == b)).map_or(sec.slides.len(), |k| k + 1);
            sec.slides.insert(pos.min(sec.slides.len()), id);
        }
        None => {
            if let Some(first) = doc.sections.first_mut() {
                first.slides.insert(0, id);
            }
        }
    }
    Ok(id)
}

fn show(sel: &mut Selection, index: usize, id: SlideId) {
    sel.slide = index;
    sel.slides = vec![id];
    sel.shapes.clear();
    sel.text = None;
    sel.cells = None;
    sel.target = Target::Slides;
}

fn design(s: &mut Session, p: &Value) -> Result<Value> {
    if bool_param(p, "check") == Some(true) {
        SlideSpec::parse(p).map_err(|e| bad("slide.design", e))?;
        return Ok(json!({}));
    }
    s.edit(|doc, sel| {
        let at = usize_param(p, "at").unwrap_or(if doc.slides.is_empty() { 0 } else { sel.slide + 1 }).min(doc.slides.len());
        let id = insert(doc, master_of(doc, sel.slide), at, p, "slide.design")?;
        show(sel, at, id);
        Ok(json!({"index": at, "id": id}))
    })
}

/// New words for a text body, each paragraph keeping the look of the one it replaces.
fn reword(old: &TextBody, words: &str) -> TextBody {
    let mut body = old.clone();
    let fallback = old.paragraphs.last().cloned().unwrap_or_default();
    body.paragraphs = words
        .replace("\r\n", "\n")
        .split('\n')
        .enumerate()
        .map(|(i, line)| {
            let like = old.paragraphs.get(i).unwrap_or(&fallback);
            let props = like.runs.first().map(|r| r.props.clone()).unwrap_or_else(|| like.end_props.clone());
            let mut p = Paragraph {
                level: like.level,
                props: like.props.clone(),
                runs: if line.is_empty() { vec![] } else { vec![Run::with(line, props)] },
                def_props: like.def_props.clone(),
                end_props: like.end_props.clone(),
            };
            super::text::apply_leading_tabs(&mut p);
            p
        })
        .collect();
    // Words that grew (a translation, say) shrink to their box rather than spill out of it
    if words.chars().count() > old.text().chars().count() && body.body.autofit != Some(AutoFit::Shape) {
        body.body.autofit = Some(AutoFit::Shrink { font_scale: Some(1.0), line_reduction: 0.0 });
    }
    body
}

/// Fits the boxes a change reworded, as typing into them would.
fn refit(s: &mut Session, reworded: &[(SlideId, ShapeId)]) -> Result<()> {
    for (slide, shape) in reworded {
        let Some(index) = s.doc()?.doc.slide_index(*slide) else { continue };
        let selection = Selection { slide: index, ..Selection::default() };
        super::text::fit_text_box_in(s, *shape, &selection)?;
    }
    Ok(())
}

/// The boxes `p`'s `texts` name on the slide at `index`.
fn reworded(doc: &Presentation, index: usize, p: &Value) -> Vec<(SlideId, ShapeId)> {
    let Some(slide) = doc.slides.get(index).map(|s| s.id) else { return vec![] };
    let texts = p.get("texts").and_then(Value::as_array);
    texts
        .into_iter()
        .flatten()
        .filter(|t| t.get("text").is_some() && t.get("cell").is_none())
        .filter_map(|t| t.get("id").and_then(Value::as_u64).and_then(|v| u32::try_from(v).ok()))
        .map(|id| (slide, ShapeId(id)))
        .collect()
}

fn find_shape(shapes: &mut [Shape], id: ShapeId) -> Option<&mut Shape> {
    for sh in shapes {
        if sh.id == id {
            return Some(sh);
        }
        if let ShapeKind::Group { children, .. } = &mut sh.kind
            && let Some(found) = find_shape(children, id)
        {
            return Some(found);
        }
    }
    None
}

/// New words for a chart's title, categories and series names; its numbers stay.
fn relabel(shape: Option<&mut Shape>, labels: &Value) -> std::result::Result<(), String> {
    let Some(ShapeKind::Chart(chart)) = shape.map(|s| &mut s.kind) else { return Err("`chart` needs the id of a chart".into()) };
    let list = |key: &str, count: usize| -> std::result::Result<Option<Vec<String>>, String> {
        let Some(values) = labels.get(key).and_then(Value::as_array) else { return Ok(None) };
        if values.len() != count {
            return Err(format!("the chart has {count} {key}, not {}", values.len()));
        }
        values
            .iter()
            .map(|v| v.as_str().map(|s| s.chars().take(200).collect()).ok_or_else(|| format!("{key} are texts")))
            .collect::<std::result::Result<_, _>>()
            .map(Some)
    };
    let categories = list("categories", chart.categories.len())?;
    let names = list("series", chart.series.len())?;
    if let Some(c) = categories {
        chart.categories = c;
    }
    if let Some(names) = names {
        for (series, name) in chart.series.iter_mut().zip(names) {
            series.name = name;
        }
    }
    if let Some(title) = labels.get("title").and_then(Value::as_str)
        && chart.title.is_some()
    {
        chart.title = Some(title.chars().take(200).collect());
    }
    Ok(())
}

fn set_texts(doc: &mut Presentation, index: usize, texts: &[Value], cmd: &str) -> Result<()> {
    let slide = doc.slides.get_mut(index).ok_or_else(|| bad(cmd, "no such slide"))?;
    let slide = Arc::make_mut(slide);
    for t in texts {
        let id = t.get("id").and_then(Value::as_u64).and_then(|v| u32::try_from(v).ok()).ok_or_else(|| bad(cmd, "each text needs an `id`"))?;
        if let Some(labels) = t.get("chart") {
            relabel(find_shape(&mut slide.shapes, ShapeId(id)), labels).map_err(|e| bad(cmd, e))?;
            continue;
        }
        let words = t.get("text").and_then(Value::as_str).ok_or_else(|| bad(cmd, "each text needs `text`"))?;
        if words.chars().count() > 5_000 {
            return Err(bad(cmd, "a text is longer than 5000 characters"));
        }
        let sh = find_shape(&mut slide.shapes, ShapeId(id)).ok_or_else(|| bad(cmd, format!("no shape {id} on that slide")))?;
        if let ShapeKind::Table(table) = &mut sh.kind {
            let cell = t.get("cell").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).collect::<Vec<_>>());
            let Some([r, c]) = cell.as_deref() else { return Err(bad(cmd, "a table needs `cell`: [row, column]")) };
            let cell = table.cell_mut(*r as usize, *c as usize).ok_or_else(|| bad(cmd, "no such cell"))?;
            cell.text = reword(&cell.text, words);
        } else {
            let old = sh.text.clone().unwrap_or_default();
            if sh.text.is_none() && sh.ph.is_none() {
                return Err(bad(cmd, format!("shape {id} holds no text")));
            }
            sh.text = Some(reword(&old, words));
        }
    }
    Ok(())
}

fn revise_at(doc: &mut Presentation, index: usize, p: &Value, cmd: &str) -> Result<Vec<String>> {
    if doc.slides.get(index).is_none() {
        return Err(bad(cmd, "no such slide"));
    }
    let texts = p.get("texts").and_then(Value::as_array).filter(|a| !a.is_empty());
    let notes = str_param(p, "notes");
    let mut removed = vec![];
    if str_param(p, "kind").is_some() {
        if texts.is_some() {
            return Err(bad(cmd, "pass `kind` or `texts`, not both"));
        }
        let spec = SlideSpec::parse(p).map_err(|e| bad(cmd, e))?;
        removed = slide_kit::redesign(doc, index, &spec).map_err(|e| bad(cmd, e))?;
    } else {
        if texts.is_none() && notes.is_none() && str_param(p, "title").is_none() {
            return Err(bad(cmd, "nothing to change: pass `kind`, `texts`, `title` or `notes`"));
        }
        if let Some(texts) = texts {
            set_texts(doc, index, texts, cmd)?;
        }
        if let Some(title) = str_param(p, "title") {
            let slide = doc.slides.get_mut(index).ok_or_else(|| bad(cmd, "no such slide"))?;
            let slide = Arc::make_mut(slide);
            let sh = slide
                .shapes
                .iter_mut()
                .find(|sh| sh.ph_type().is_some_and(|k| k.is_title()))
                .ok_or_else(|| bad(cmd, "that slide has no title box"))?;
            let old = sh.text.clone().unwrap_or_default();
            sh.text = Some(reword(&old, title));
        }
        if let Some(n) = notes
            && let Some(slide) = doc.slides.get_mut(index)
        {
            Arc::make_mut(slide).notes = TextBody::from_text(n);
        }
    }
    Ok(removed)
}

fn revise(s: &mut Session, p: &Value) -> Result<Value> {
    let chosen = opt_usize_param(p, "index", "slide.revise")?;
    if bool_param(p, "check") == Some(true) {
        // Tried on a copy, so what would be refused is said without changing anything
        let st = s.doc()?;
        let mut doc = (*st.doc).clone();
        let removed = revise_at(&mut doc, chosen.unwrap_or(st.selection.slide), p, "slide.revise")?;
        return Ok(json!({"removed": removed}));
    }
    let mut changed = vec![];
    let out = s.edit(|doc, sel| {
        let index = chosen.unwrap_or(sel.slide);
        let removed = revise_at(doc, index, p, "slide.revise")?;
        changed = reworded(doc, index, p);
        sel.shapes.clear();
        sel.text = None;
        sel.cells = None;
        Ok(json!({"index": index, "removed": removed}))
    })?;
    refit(s, &changed)?;
    Ok(out)
}

fn apply(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "deck.apply";
    let ops = p.get("ops").and_then(Value::as_array).filter(|a| !a.is_empty()).ok_or_else(|| bad(CMD, "`ops` is missing"))?;
    if ops.len() > MAX_OPS {
        return Err(bad(CMD, format!("at most {MAX_OPS} changes at once")));
    }
    let mut changed = vec![];
    let out = s.edit(|doc, sel| {
        // Ops name slides by where they were before any change
        let ids: Vec<SlideId> = doc.slides.iter().map(|s| s.id).collect();
        let current = ids.get(sel.slide).copied();
        let mut gone = vec![];
        // Slides added after the same slide stay in the order given
        let mut last_added: Vec<(SlideId, SlideId)> = vec![];
        for op in ops {
            let kind = str_param(op, "op").ok_or_else(|| bad(CMD, "every change needs `op`"))?;
            let named = |key: &str| usize_param(op, key).and_then(|i| ids.get(i).copied());
            let here = |doc: &Presentation| {
                named("slide").and_then(|id| doc.slide_index(id)).ok_or_else(|| bad(CMD, format!("`{kind}` needs an existing `slide`")))
            };
            match kind {
                "add" => {
                    let after = named("after");
                    let anchor = after.and_then(|a| last_added.iter().find(|(k, _)| *k == a).map(|(_, v)| *v).or(Some(a)));
                    let at =
                        anchor.and_then(|id| doc.slide_index(id)).map_or(if op.get("after").is_some() { 0 } else { doc.slides.len() }, |i| i + 1);
                    let master = master_of(doc, at.saturating_sub(1));
                    let id = insert(doc, master, at, op, CMD)?;
                    if let (Some(picture), Some(i)) = (op.get("picture"), doc.slide_index(id)) {
                        place_picture(doc, i, picture, CMD)?;
                    }
                    if let Some(a) = after {
                        last_added.retain(|(k, _)| *k != a);
                        last_added.push((a, id));
                    }
                }
                "revise" => {
                    let i = here(doc)?;
                    revise_at(doc, i, op, CMD)?;
                    changed.extend(reworded(doc, i, op));
                }
                "delete" => {
                    let i = here(doc)?;
                    gone.push(doc.slides.remove(i).id);
                }
                "move" => {
                    let i = here(doc)?;
                    let to = usize_param(op, "to").ok_or_else(|| bad(CMD, "`move` needs `to`"))?;
                    let slide = doc.slides.remove(i);
                    doc.slides.insert(to.min(doc.slides.len()), slide);
                }
                "hide" => {
                    let i = here(doc)?;
                    if let Some(slide) = doc.slides.get_mut(i) {
                        Arc::make_mut(slide).hidden = bool_param(op, "hidden").unwrap_or(true);
                    }
                }
                "notes" => {
                    let i = here(doc)?;
                    let text = str_param(op, "notes").ok_or_else(|| bad(CMD, "`notes` is missing"))?;
                    if let Some(slide) = doc.slides.get_mut(i) {
                        Arc::make_mut(slide).notes = TextBody::from_text(text);
                    }
                }
                other => return Err(bad(CMD, format!("no change called `{other}`"))),
            }
        }
        if doc.slides.is_empty() {
            return Err(bad(CMD, "a presentation keeps at least one slide"));
        }
        super::slide::prune_deleted_slides(doc, &gone);
        let index = current.and_then(|id| doc.slide_index(id)).unwrap_or_else(|| sel.slide.min(doc.slides.len().saturating_sub(1)));
        if let Some(slide) = doc.slides.get(index) {
            show(sel, index, slide.id);
        }
        Ok(json!({"slides": doc.slides.len()}))
    })?;
    refit(s, &changed)?;
    Ok(out)
}

/// Crops a picture of `size` pixels to the shape of `rect`, so filling it does not stretch it.
fn crop_to(size: (u32, u32), rect: Xfrm) -> [f64; 4] {
    let (image, frame) = (f64::from(size.0.max(1)) / f64::from(size.1.max(1)), rect.w / rect.h.max(1e-9));
    if image > frame {
        let c = (1.0 - frame / image) / 2.0;
        [c, 0.0, c, 0.0]
    } else {
        let c = (1.0 - image / frame) / 2.0;
        [0.0, c, 0.0, c]
    }
}

/// The bytes of a picture that can be placed, with its type and size in pixels.
fn picture_bytes(p: &Value, cmd: &str) -> Result<(String, Vec<u8>, &'static str, (u32, u32))> {
    let (name, bytes) = super::insert::media_bytes(p, cmd)?;
    let content = if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else {
        return Err(bad(cmd, "the picture is neither PNG nor JPEG"));
    };
    let image = deckcraft_render::decode_image(&bytes).ok_or_else(|| bad(cmd, "the picture can't be read"))?;
    Ok((name, bytes, content, (image.width(), image.height())))
}

/// Puts the picture `p` describes on slide `index`: in place of `replace`, else in the empty picture placeholder, else in
/// the middle. Returns the picture's id.
fn place_picture(doc: &mut Presentation, index: usize, p: &Value, cmd: &str) -> Result<ShapeId> {
    let (name, bytes, content, size) = picture_bytes(p, cmd)?;
    let alt = str_param(p, "alt").unwrap_or(&name).to_string();
    let replace = opt_usize_param(p, "replace", cmd)?.and_then(|v| u32::try_from(v).ok()).map(ShapeId);
    let slide_size = doc.slide_size;
    // Where a placeholder without a place of its own sits comes from its layout
    let at = crate::Selection { slide: index, ..Default::default() };
    let target = doc.slides.get(index).and_then(|slide| {
        let found = match replace {
            Some(id) => slide.shapes.iter().find(|sh| sh.id == id && matches!(sh.kind, ShapeKind::Picture { .. })),
            None => slide
                .shapes
                .iter()
                .find(|sh| sh.ph_type() == Some(PhType::Picture) && sh.kind == ShapeKind::Shape && sh.text.as_ref().is_none_or(|t| t.is_empty())),
        };
        found.map(|sh| (sh.id, super::xfrm_of(doc, &at, sh)))
    });
    if replace.is_some() && target.is_none() {
        return Err(bad(cmd, "there is no such picture on the slide"));
    }
    let media = doc.add_media(&name, content, bytes).ok_or_else(|| bad(cmd, "too many files"))?;
    let rect = match target {
        Some((_, rect)) => rect,
        None => {
            let ratio = f64::from(size.1.max(1)) / f64::from(size.0.max(1));
            let w = (slide_size.width * 0.6).min(slide_size.height * 0.7 / ratio);
            Xfrm::new((slide_size.width - w) / 2.0, (slide_size.height - w * ratio) / 2.0, w, w * ratio)
        }
    };
    let kind = ShapeKind::Picture { fill: PictureFill { media, crop: crop_to(size, rect), ..Default::default() } };
    let id = match target {
        Some((id, _)) => id,
        None => ShapeId(doc.alloc_id().ok_or_else(|| bad(cmd, "too many shapes"))?),
    };
    let slide = Arc::make_mut(doc.slides.get_mut(index).ok_or_else(|| bad(cmd, "no such slide"))?);
    match slide.shapes.iter_mut().find(|sh| sh.id == id) {
        Some(sh) => {
            sh.kind = kind;
            sh.xfrm = Some(rect);
            sh.text = None;
            sh.descr = alt;
        }
        None => slide.shapes.push(Shape { id, name: format!("Picture {}", id.0), xfrm: Some(rect), kind, descr: alt, ..Default::default() }),
    }
    Ok(id)
}

fn picture(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "slide.picture";
    if bool_param(p, "background") == Some(true) {
        picture_bytes(p, CMD)?;
        let data = p.get("data").cloned().unwrap_or_default();
        s.execute("design.background", &json!({"picture": data}))?;
        return Ok(json!({}));
    }
    s.edit(|doc, sel| {
        let id = place_picture(doc, sel.slide, p, CMD)?;
        sel.shapes = vec![id];
        sel.text = None;
        Ok(json!({"id": id}))
    })
}

fn music(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "slide.music";
    let (name, bytes) = super::insert::media_bytes(p, CMD)?;
    let content = if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE") {
        "audio/wav"
    } else if bytes.starts_with(b"ID3") || bytes.first() == Some(&0xFF) && bytes.get(1).is_some_and(|b| b & 0xE0 == 0xE0) {
        "audio/mpeg"
    } else {
        return Err(bad(CMD, "the music is neither MP3 nor WAV"));
    };
    let duration_ms = deckcraft_media::probe(&Arc::new(bytes.clone())).map_or(0, |i| i.duration_ms.min(u32::MAX as u64) as u32);
    let volume = p.get("volume").and_then(Value::as_f64).unwrap_or(0.35).clamp(0.0, 1.0);
    let all = bool_param(p, "all").unwrap_or(true);
    s.edit(|doc, sel| {
        let index = if all { 0 } else { sel.slide };
        let media = doc.add_media(&name, content, bytes).ok_or_else(|| bad(CMD, "too many files"))?;
        let id = ShapeId(doc.alloc_id().ok_or_else(|| bad(CMD, "too many shapes"))?);
        let size = doc.slide_size;
        let clip = MediaClip {
            media,
            volume,
            duration_ms,
            autoplay: true,
            loop_play: true,
            play_across_slides: true,
            hide_while_not_playing: true,
            ..Default::default()
        };
        let slide = Arc::make_mut(doc.slides.get_mut(index).ok_or_else(|| bad(CMD, "no such slide"))?);
        let xfrm = Xfrm::new(size.width - 60.0, size.height - 60.0, 48.0, 48.0);
        slide.shapes.push(Shape {
            id,
            name: format!("Music {}", id.0),
            xfrm: Some(xfrm),
            kind: ShapeKind::Media(clip),
            descr: name,
            ..Default::default()
        });
        Ok(json!({"id": id, "slide": index}))
    })
}
