use std::collections::HashSet;

use serde_json::json;

use super::*;
use crate::Session;

#[test]
fn every_starter_opens_on_its_theme_and_is_a_clean_document() {
    let mut s = Session::new();
    for starter in starters() {
        s.execute("file.new", &json!({"template": starter.name.to_lowercase()})).unwrap();
        let st = s.active().unwrap();
        assert_eq!(st.doc.masters[0].theme.name, starter.theme, "{}", starter.name);
        assert_eq!(st.doc.slides.len(), starter.slides.len(), "{}", starter.name);
        assert!(!st.is_dirty(), "{}", starter.name);
        assert!(st.history.undo.is_empty(), "{}", starter.name);
        assert_eq!(st.selection.slide, 0);
    }
    let listed = s.execute("file.templates", &json!({})).unwrap();
    assert_eq!(listed["templates"].as_array().map(Vec::len), Some(starters().len()));
}

#[test]
fn every_starter_mixes_slide_kinds() {
    for starter in starters() {
        let kinds: HashSet<&str> = starter.specs().unwrap().iter().map(|s| s.kind.name()).collect();
        assert!(kinds.len() >= 7, "{} has only {kinds:?}", starter.name);
    }
}

#[test]
fn search_matches_name_and_summary() {
    assert_eq!(matching("bauhaus").iter().map(|t| t.name).collect::<Vec<_>>(), vec!["Bauhaus"]);
    assert_eq!(matching("").len(), starters().len());
    assert!(matching("zzzz").is_empty());
}

#[test]
fn unknown_blank_and_theme_are_refused() {
    let mut s = Session::new();
    let unknown = s.execute("file.new", &json!({"template": "Ion"})).unwrap_err();
    assert!(unknown.to_string().contains("Aurora"), "{unknown}");
    let both = s.execute("file.new", &json!({"template": "Candy", "theme": "Harbor"})).unwrap_err();
    assert!(both.to_string().contains("not both"), "{both}");
    let blank = s.execute("file.new", &json!({"template": "Candy", "blank": true})).unwrap_err();
    assert!(blank.to_string().contains("blank"), "{blank}");
    assert!(s.active().is_none());
}

#[test]
fn every_starter_round_trips_through_pptx() {
    for starter in starters() {
        let doc = build(starter.name, defaults::WIDE).unwrap();
        let bytes = deckcraft_pptx::export(&doc).unwrap();
        let back = deckcraft_pptx::import(&bytes).unwrap();
        assert_eq!(back.slides.len(), doc.slides.len(), "{}", starter.name);
        for (before, after) in doc.slides.iter().zip(back.slides.iter()) {
            assert_eq!(after.title(), before.title(), "{}", starter.name);
            assert_eq!(after.shapes.len(), before.shapes.len(), "{}: {}", starter.name, before.title());
        }
    }
}
