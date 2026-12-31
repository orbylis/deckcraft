//! What a designed slide says: its kind and content, read from command parameters and checked.

use deckcraft_model::chart::ChartType;
use serde_json::Value;

/// The longest title or label.
const MAX_TITLE: usize = 160;
/// The longest body text, quote or cell.
const MAX_TEXT: usize = 600;
/// The longest speaker notes.
const MAX_NOTES: usize = 20_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Cover,
    Agenda,
    Section,
    Bullets,
    TwoColumn,
    Comparison,
    Cards,
    Stats,
    Quote,
    Timeline,
    Process,
    Chart,
    Table,
    Picture,
    Closing,
}

pub const KINDS: &[(&str, Kind)] = &[
    ("cover", Kind::Cover),
    ("agenda", Kind::Agenda),
    ("section", Kind::Section),
    ("bullets", Kind::Bullets),
    ("two-column", Kind::TwoColumn),
    ("comparison", Kind::Comparison),
    ("cards", Kind::Cards),
    ("stats", Kind::Stats),
    ("quote", Kind::Quote),
    ("timeline", Kind::Timeline),
    ("process", Kind::Process),
    ("chart", Kind::Chart),
    ("table", Kind::Table),
    ("picture", Kind::Picture),
    ("closing", Kind::Closing),
];

impl Kind {
    pub fn parse(name: &str) -> Option<Kind> {
        let norm = |x: &str| x.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
        let k = norm(name);
        KINDS.iter().find(|(n, _)| norm(n) == k).map(|(_, kind)| *kind)
    }

    pub fn name(self) -> &'static str {
        KINDS.iter().find(|(_, k)| *k == self).map_or("bullets", |(n, _)| n)
    }

    /// How many items the kind takes.
    fn items(self) -> (usize, usize) {
        match self {
            Kind::Agenda => (1, 8),
            Kind::Bullets => (1, 10),
            Kind::Cards => (2, 4),
            Kind::Stats => (1, 4),
            Kind::Timeline | Kind::Process => (2, 6),
            _ => (0, 0),
        }
    }
}

/// One entry of a list: a heading (or value, date) and the words under it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub title: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Column {
    pub heading: String,
    pub items: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChartSpec {
    pub kind: ChartType,
    pub categories: Vec<String>,
    pub series: Vec<(String, Vec<f64>)>,
}

#[derive(Clone, Debug)]
pub struct SlideSpec {
    pub kind: Kind,
    pub title: Option<String>,
    pub subtitle: String,
    pub items: Vec<Item>,
    pub left: Column,
    pub right: Column,
    pub quote: String,
    pub attribution: String,
    pub takeaway: String,
    pub chart: Option<ChartSpec>,
    pub table: Vec<Vec<String>>,
    pub notes: Option<String>,
}

fn clipped(text: &str, max: usize, what: &str) -> Result<String, String> {
    let t = text.trim();
    if t.chars().count() > max {
        return Err(format!("{what} is longer than {max} characters"));
    }
    Ok(t.to_string())
}

fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn field(p: &Value, keys: &[&str], max: usize) -> Result<String, String> {
    let found = keys.iter().filter_map(|k| p.get(*k)).map(text_of).find(|s| !s.trim().is_empty()).unwrap_or_default();
    clipped(&found, max, keys.first().copied().unwrap_or("text"))
}

fn strings(v: Option<&Value>, max: usize, what: &str) -> Result<Vec<String>, String> {
    let Some(list) = v.and_then(Value::as_array) else { return Ok(vec![]) };
    if list.len() > max {
        return Err(format!("{what} takes at most {max} entries"));
    }
    // Leading tabs are an outline level: only the end is trimmed
    list.iter()
        .map(|x| {
            let t = text_of(x);
            if t.chars().count() > MAX_TEXT {
                return Err(format!("an entry of {what} is longer than {MAX_TEXT} characters"));
            }
            Ok(t.trim_end().to_string())
        })
        .filter(|r| r.as_ref().map_or(true, |t| !t.trim().is_empty()))
        .collect()
}

fn item(v: &Value) -> Result<Item, String> {
    if v.is_object() {
        let title = field(v, &["title", "value", "date", "heading"], MAX_TITLE)?;
        let text = field(v, &["text", "label", "detail"], MAX_TEXT)?;
        return Ok(Item { title, text });
    }
    let raw = text_of(v);
    if raw.chars().count() > MAX_TEXT {
        return Err(format!("an item is longer than {MAX_TEXT} characters"));
    }
    Ok(Item { title: raw.trim_end().to_string(), text: String::new() })
}

fn column(v: Option<&Value>) -> Result<Column, String> {
    let Some(v) = v else { return Ok(Column::default()) };
    if v.is_array() {
        return Ok(Column { heading: String::new(), items: strings(Some(v), 8, "a column")? });
    }
    Ok(Column { heading: field(v, &["heading", "title"], MAX_TITLE)?, items: strings(v.get("items"), 8, "a column")? })
}

fn chart(v: Option<&Value>) -> Result<Option<ChartSpec>, String> {
    let Some(v) = v.filter(|v| v.is_object()) else { return Ok(None) };
    let categories = strings(v.get("categories"), 12, "chart categories")?;
    let list = v.get("series").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    if categories.is_empty() || list.is_empty() || list.len() > 4 {
        return Err("a chart needs categories and one to four series".into());
    }
    let mut series = vec![];
    for s in list {
        let name = field(s, &["name"], MAX_TITLE)?;
        let values: Vec<f64> = s
            .get("values")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|x| x.as_f64().or_else(|| x.as_str().and_then(|t| t.trim().parse().ok()))).collect())
            .unwrap_or_default();
        if values.len() != categories.len() || values.iter().any(|x| !x.is_finite()) {
            return Err(format!("every chart series needs one number for each of the {} categories", categories.len()));
        }
        series.push((if name.is_empty() { format!("Series {}", series.len() + 1) } else { name }, values));
    }
    let kind = crate::cmd::insert::chart_type(v.get("type").and_then(Value::as_str).unwrap_or("column"));
    Ok(Some(ChartSpec { kind, categories, series }))
}

fn table(v: Option<&Value>) -> Result<Vec<Vec<String>>, String> {
    let Some(rows) = v.and_then(Value::as_array) else { return Ok(vec![]) };
    if rows.len() > 8 {
        return Err("a table takes at most 8 rows".into());
    }
    rows.iter()
        .map(|r| {
            let cells = r.as_array().ok_or("every table row is a list of cells")?;
            if cells.is_empty() || cells.len() > 6 {
                return Err("a table row takes one to six cells".to_string());
            }
            cells.iter().map(|c| clipped(&text_of(c), MAX_TITLE, "a table cell")).collect()
        })
        .collect()
}

impl SlideSpec {
    /// Reads a spec from command parameters, saying what is wrong with one that can't be drawn.
    pub fn parse(p: &Value) -> Result<SlideSpec, String> {
        let name = p.get("kind").and_then(Value::as_str).ok_or("`kind` is missing")?;
        let kind = Kind::parse(name).ok_or_else(|| {
            let all: Vec<&str> = KINDS.iter().map(|(n, _)| *n).collect();
            format!("no slide kind `{name}`; use {}", all.join(", "))
        })?;
        let title = p.get("title").map(text_of).map(|t| clipped(&t, MAX_TITLE, "title")).transpose()?;
        let notes = p.get("notes").map(text_of).map(|t| clipped(&t, MAX_NOTES, "notes")).transpose()?;
        let (min, max) = kind.items();
        let raw = p.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
        let items: Vec<Item> = raw.iter().map(item).collect::<Result<_, _>>()?;
        let items: Vec<Item> = items.into_iter().filter(|i| !i.title.trim().is_empty() || !i.text.is_empty()).collect();
        if max > 0 && (items.len() < min || items.len() > max) {
            return Err(format!("a {} slide takes {min} to {max} items, not {}", kind.name(), items.len()));
        }
        let spec = SlideSpec {
            kind,
            title,
            subtitle: field(p, &["subtitle", "text"], MAX_TEXT)?,
            items,
            left: column(p.get("left"))?,
            right: column(p.get("right"))?,
            quote: field(p, &["quote"], MAX_TEXT)?,
            attribution: field(p, &["attribution", "by"], MAX_TITLE)?,
            takeaway: field(p, &["takeaway", "caption"], MAX_TEXT)?,
            chart: chart(p.get("chart"))?,
            table: table(p.get("table"))?,
            notes,
        };
        match kind {
            Kind::Quote if spec.quote.is_empty() => Err("a quote slide needs `quote`".into()),
            Kind::Chart if spec.chart.is_none() => Err("a chart slide needs `chart`".into()),
            Kind::Table if spec.table.is_empty() => Err("a table slide needs `table`".into()),
            Kind::TwoColumn | Kind::Comparison if spec.left.items.is_empty() || spec.right.items.is_empty() => {
                Err(format!("a {} slide needs `left` and `right` with items", kind.name()))
            }
            _ => Ok(spec),
        }
    }
}
