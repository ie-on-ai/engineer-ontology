//! `cases/<id>/card.json` of the done cases: optional bilingual (`ko` / `en`) public cards.
//! The card of an unfinished case is not opened.
//!
//! Read here: that the file has `domain`, `parts` and `mechanism` of their shapes, and that
//! `lists/domains.json` is present whenever any done case carries a card. Whether `domain` is on
//! `lists/domains.json` is checked through the declaration (`books`); whether the case's datasets
//! allow publishing is for the cross-checks.

use crate::model::{Bilingual, Card, Repo};
use crate::problem::Problem;
use crate::reader::{self, Object, Sink};
use serde_json::Value;
use std::path::Path;

const TOP: [&str; 3] = ["domain", "parts", "mechanism"];
const BILINGUAL: [&str; 2] = ["ko", "en"];

pub fn load(root: &Path, repo: &mut Repo, problems: &mut Vec<Problem>) {
    let mut any_card = false;
    for case in &mut repo.cases {
        let rel = format!("cases/{}/card.json", case.id);
        case.has_card_file = root.join(&rel).is_file();
        if case.has_card_file {
            any_card = true;
            case.card = read_card(root, &rel, problems);
        }
    }
    if any_card && !root.join("lists/domains.json").is_file() {
        problems.push(Problem::new("lists/domains.json", "file", "missing"));
    }
}

fn read_card(root: &Path, rel: &str, problems: &mut Vec<Problem>) -> Option<Card> {
    let top = reader::read_object(root, rel, problems)?;
    let mut sink = Sink::new(rel, problems);
    let sink = &mut sink;

    reader::no_other_fields(&top, &TOP, "", sink);
    let domain = reader::text_not_blank(&top, "domain", "", sink);
    let parts = reader::present(&top, "parts", "", sink).and_then(|v| read_parts(v, sink));
    let mechanism = reader::present(&top, "mechanism", "", sink).and_then(|v| read_mechanism(v, sink));

    if sink.added() > 0 {
        return None;
    }
    Some(Card { domain: domain?, parts: parts?, mechanism: mechanism? })
}

fn read_parts(value: &Value, sink: &mut Sink) -> Option<Bilingual<Vec<String>>> {
    let map = reader::as_object(value, "parts", sink)?;
    reader::no_other_fields(map, &BILINGUAL, "parts", sink);
    let ko_items = non_empty_list(map, "ko", "parts", sink);
    let en_items = non_empty_list(map, "en", "parts", sink);
    let ko = ko_items.and_then(|items| reader::each(items, "parts.ko", sink, reader::as_text_not_blank));
    let en = en_items.and_then(|items| reader::each(items, "parts.en", sink, reader::as_text_not_blank));
    if let (Some(ko_items), Some(en_items)) = (ko_items, en_items)
        && ko_items.len() != en_items.len()
    {
        sink.add("parts", format!("ko has {}, en has {}", crate::text::counted(ko_items.len(), "item", "items"), en_items.len()));
    }
    Some(Bilingual { ko: ko?, en: en? })
}

fn non_empty_list<'v>(map: &'v Object, key: &str, prefix: &str, sink: &mut Sink) -> Option<&'v Vec<Value>> {
    let items = reader::list(map, key, prefix, sink)?;
    if items.is_empty() {
        sink.add(reader::at(prefix, key), "is empty");
        return None;
    }
    Some(items)
}

fn read_mechanism(value: &Value, sink: &mut Sink) -> Option<Bilingual<String>> {
    let map = reader::as_object(value, "mechanism", sink)?;
    reader::no_other_fields(map, &BILINGUAL, "mechanism", sink);
    let ko = reader::text_not_blank(map, "ko", "mechanism", sink);
    let en = reader::text_not_blank(map, "en", "mechanism", sink);
    Some(Bilingual { ko: ko?, en: en? })
}
