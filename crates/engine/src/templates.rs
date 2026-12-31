//! Original starter presentations for File › New.
//!
//! Each deck is a few slides of our own text on one of our themes. Nothing here is copied from
//! another product's templates.

use std::sync::Arc;

use deckcraft_geom::Size;
use deckcraft_model::{Presentation, defaults};
use serde_json::Value;

use crate::Result;
use crate::cmd::bad;
use crate::slide_kit::{self, SlideSpec, art::Art};

mod decks;

/// A starter deck shown in the template gallery. Its theme has the same name.
pub struct Starter {
    pub name: &'static str,
    pub summary: &'static str,
    pub theme: &'static str,
    pub art: Art,
    /// One [`SlideSpec`] per slide, as JSON.
    pub slides: &'static [&'static str],
}

impl Starter {
    /// The content of each slide.
    pub fn specs(&self) -> Result<Vec<SlideSpec>> {
        self.slides
            .iter()
            .map(|text| {
                let value: Value = serde_json::from_str(text).map_err(|e| bad("file.new", format!("template `{}`: {e}", self.name)))?;
                SlideSpec::parse(&value).map_err(|e| bad("file.new", format!("template `{}`: {e}", self.name)))
            })
            .collect()
    }
}

/// The starter gallery, in the order File › New shows it.
pub fn starters() -> &'static [Starter] {
    decks::STARTERS
}

/// Starters whose name, summary, theme or a slide title contains `query` (empty matches all).
pub fn matching(query: &str) -> Vec<&'static Starter> {
    let q = query.trim().to_lowercase();
    let hit = |text: &str| text.to_lowercase().contains(&q);
    starters().iter().filter(|t| q.is_empty() || hit(t.name) || hit(t.summary) || hit(t.theme) || t.slides.iter().any(|slide| hit(slide))).collect()
}

pub fn find(name: &str) -> Option<&'static Starter> {
    let name = name.trim();
    starters().iter().find(|t| t.name.eq_ignore_ascii_case(name))
}

/// A new presentation filled with `name`'s slides. `size` is the slide size in points.
pub fn build(name: &str, size: Size) -> Result<Presentation> {
    let starter = find(name).ok_or_else(|| {
        let names = starters().iter().map(|t| t.name).collect::<Vec<_>>().join(", ");
        bad("file.new", format!("no template `{name}`; use {names}"))
    })?;
    let theme = deckcraft_model::theme::builtin_themes()
        .into_iter()
        .find(|t| t.name.eq_ignore_ascii_case(starter.theme))
        .ok_or_else(|| bad("file.new", format!("template `{}` names a missing theme `{}`", starter.name, starter.theme)))?;
    let mut doc = defaults::blank_presentation(size, theme, false);
    slide_kit::art::apply(&mut doc, starter.art).map_err(|e| bad("file.new", e))?;
    for spec in starter.specs()? {
        let slide = slide_kit::build(&mut doc, 0, &spec).map_err(|e| bad("file.new", e))?;
        doc.slides.push(Arc::new(slide));
    }
    Ok(doc)
}

#[cfg(test)]
mod tests;
