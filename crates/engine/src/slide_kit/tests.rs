use serde_json::{Value, json};

use super::*;
use crate::Session;

fn sample(kind: &str) -> Value {
    json!({
        "kind": kind, "title": "A title", "subtitle": "Under it", "items": ["One", "Two", "Three"],
        "left": {"heading": "Left", "items": ["a"]}, "right": {"heading": "Right", "items": ["b"]},
        "quote": "Said once", "attribution": "Someone",
        "chart": {"categories": ["x", "y"], "series": [{"name": "s", "values": [1, 2]}]},
        "table": [["h", "i"], ["1", "2"]], "notes": "Say this"
    })
}

fn deck() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({})).unwrap();
    s
}

fn count(s: &Session) -> usize {
    s.doc().unwrap().doc.slides.len()
}

#[test]
fn every_kind_is_one_undo_step_with_its_notes() {
    for (name, _) in KINDS {
        let mut s = deck();
        let made = s.execute("slide.design", &sample(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(made["index"], 1, "{name}");
        assert_eq!(s.doc().unwrap().doc.slides[1].notes_text(), "Say this", "{name}");
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(count(&s), 1, "{name}");
    }
}

#[test]
fn a_slide_that_cannot_be_drawn_is_refused_and_changes_nothing() {
    let mut s = deck();
    for bad in [
        json!({"kind": "nope"}),
        json!({"kind": "stats", "items": []}),
        json!({"kind": "cards", "items": ["a", "b", "c", "d", "e"]}),
        json!({"kind": "chart", "chart": {"categories": ["x"], "series": [{"values": []}]}}),
        json!({"kind": "quote"}),
    ] {
        assert!(s.execute("slide.design", &bad).is_err(), "{bad}");
    }
    assert_eq!(count(&s), 1);
}

#[test]
fn redesign_keeps_the_notes_and_the_title() {
    let mut s = deck();
    s.execute("slide.design", &sample("bullets")).unwrap();
    s.execute("slide.revise", &json!({"kind": "timeline", "items": ["May", "June"]})).unwrap();
    let st = s.doc().unwrap();
    assert_eq!(st.doc.slides[1].title(), "A title");
    assert_eq!(st.doc.slides[1].notes_text(), "Say this");
    assert_eq!(count(&s), 2);
}

#[test]
fn rewording_keeps_the_box_and_is_refused_for_a_missing_shape() {
    let mut s = deck();
    s.execute("slide.design", &sample("cards")).unwrap();
    let id = s.doc().unwrap().doc.slides[1].shapes.iter().find(|sh| sh.text.as_ref().is_some_and(|t| t.text().starts_with("One"))).unwrap().id;
    s.execute("slide.revise", &json!({"texts": [{"id": id.0, "text": "Changed"}]})).unwrap();
    let text = s.doc().unwrap().doc.slides[1].shapes.iter().find(|sh| sh.id == id).and_then(|sh| sh.text.as_ref()).unwrap().text();
    assert_eq!(text, "Changed");
    assert!(s.execute("slide.revise", &json!({"texts": [{"id": 999_999, "text": "x"}]})).is_err());
}

#[test]
fn a_batch_applies_all_or_nothing_in_one_undo_step() {
    let mut s = deck();
    s.execute("slide.design", &sample("bullets")).unwrap();
    let bad = json!({"ops": [{"op": "delete", "slide": 0}, {"op": "notes", "slide": 9, "notes": "x"}]});
    assert!(s.execute("deck.apply", &bad).is_err());
    assert_eq!(count(&s), 2);
    let mut add = sample("section");
    add["op"] = json!("add");
    add["after"] = json!(0);
    s.execute("deck.apply", &json!({"ops": [add, {"op": "delete", "slide": 0}, {"op": "notes", "slide": 1, "notes": "new"}]})).unwrap();
    let st = s.doc().unwrap();
    assert_eq!(st.doc.slides.len(), 2);
    assert_eq!(st.doc.slides[1].notes_text(), "new");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(s.doc().unwrap().doc.slides[1].notes_text(), "Say this");
}

#[test]
fn chart_labels_are_reworded_and_longer_words_shrink_to_their_box() {
    let mut s = deck();
    s.execute("slide.design", &sample("chart")).unwrap();
    let chart = s.doc().unwrap().doc.slides[1].shapes.iter().find(|sh| sh.kind_name() == "chart").unwrap().id;
    let relabel = |names: Value| json!({"texts": [{"id": chart.0, "chart": {"categories": names, "series": ["Ventes"]}}]});
    assert!(s.execute("slide.revise", &relabel(json!(["un"]))).is_err());
    s.execute("slide.revise", &relabel(json!(["un", "deux"]))).unwrap();
    let st = s.doc().unwrap();
    let deckcraft_model::ShapeKind::Chart(c) = &st.doc.slides[1].shapes.iter().find(|sh| sh.id == chart).unwrap().kind else { panic!("not a chart") };
    assert_eq!(c.categories, ["un", "deux"]);
    assert_eq!(c.series[0].name, "Ventes");
    assert_eq!(c.series[0].values, [Some(1.0), Some(2.0)]);

    s.execute("slide.design", &sample("cards")).unwrap();
    let id = s.doc().unwrap().doc.slides[2].shapes.iter().find(|sh| sh.text.as_ref().is_some_and(|t| t.text().starts_with("One"))).unwrap().id;
    s.execute("slide.revise", &json!({"texts": [{"id": id.0, "text": "A far longer piece of writing. ".repeat(40)}]})).unwrap();
    let body = s.doc().unwrap().doc.slides[2].shapes.iter().find(|sh| sh.id == id).and_then(|sh| sh.text.clone()).unwrap();
    assert!(
        matches!(body.body.autofit, Some(deckcraft_model::text::AutoFit::Shrink { font_scale: Some(f), .. }) if f < 1.0),
        "{:?}",
        body.body.autofit
    );
}

#[test]
fn a_made_picture_fills_its_place_and_music_runs_through_the_show() {
    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAADklEQVR4nGP4z8DwHwQBEPgD/U6VwW8AAAAASUVORK5CYII=";
    let mut s = deck();
    s.execute("slide.design", &sample("picture")).unwrap();
    let before = s.doc().unwrap().doc.slides[1].shapes.len();
    let made = s.execute("slide.picture", &json!({"data": PNG, "alt": "a lighthouse"})).unwrap();
    {
        let st = s.doc().unwrap();
        let shapes = &st.doc.slides[1].shapes;
        assert_eq!(shapes.len(), before, "the placeholder is filled, not covered");
        let picture = shapes.iter().find(|sh| sh.kind_name() == "picture").unwrap();
        assert_eq!(picture.descr, "a lighthouse");
    }
    s.execute("slide.picture", &json!({"data": PNG, "replace": made["id"]})).unwrap();
    assert!(s.execute("slide.picture", &json!({"data": PNG, "replace": 999_999})).is_err());
    assert!(s.execute("slide.picture", &json!({"data": "aGVsbG8="})).is_err());

    let add = json!({"op": "add", "kind": "picture", "title": "Harbour", "picture": {"data": PNG, "alt": "boats"}});
    s.execute("deck.apply", &json!({"ops": [add]})).unwrap();
    assert!(s.doc().unwrap().doc.slides.last().unwrap().shapes.iter().any(|sh| sh.kind_name() == "picture" && sh.descr == "boats"));

    let song = "SUQzBAAAAAAAAA==";
    s.execute("slide.music", &json!({"data": song})).unwrap();
    let st = s.doc().unwrap();
    let clip = st.doc.slides[0]
        .shapes
        .iter()
        .find_map(|sh| match &sh.kind {
            deckcraft_model::ShapeKind::Media(m) => Some(m),
            _ => None,
        })
        .unwrap();
    assert!(clip.autoplay && clip.loop_play && clip.play_across_slides && clip.hide_while_not_playing);
}
