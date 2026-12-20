//! `cases/<id>/handoffs/<n>-<stage>[.r<k>].json`: what one stage of a case handed to the next.
//!
//! Read here: the name and the form of each manifest. Whether the manifests agree with each other,
//! with the files they carry and with the case is for `crate::handoff`.

use super::file_names;
use crate::hash;
use crate::model::{Carried, Claim, ClaimKind, Manifest, Obligation, Owed, Upstream};
use crate::problem::Problem;
use crate::reader::{self, Object, Sink, at, shown};
use serde_json::Value;
use std::path::Path;

pub const FORMAT: &str = "ea-handoff-1";
pub const CLAIM_KINDS: [(&str, ClaimKind); 4] = [
    ("predicted", ClaimKind::Predicted),
    ("measured", ClaimKind::Measured),
    ("decided", ClaimKind::Decided),
    ("demo-fixture", ClaimKind::DemoFixture),
];
const STATES: [(&str, Owed); 3] = [("open", Owed::Open), ("carried", Owed::Carried), ("met", Owed::Met)];
const FIELDS: [&str; 12] =
    ["format", "case", "stage", "rev", "by", "made", "supersedes_manifest_sha256", "upstream", "carries", "claims", "obligations", "pack"];

/// The place, the stage and the revision that a manifest, or the folder beside it, is named for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    pub number: u64,
    pub stage: String,
    pub rev: u64,
}

/// What `stem`, the name without `.json`, says: `2-model` is revision 1, `2-model.r2` revision 2.
pub fn name_of(stem: &str) -> Option<Name> {
    let (number, rest) = stem.split_once('-')?;
    let (stage, rev) = match rest.split_once('.') {
        None => (rest, 1),
        Some((stage, rev)) => (stage, whole(rev.strip_prefix('r')?)?),
    };
    is_stage(stage).then_some(Name { number: whole(number)?, stage: stage.to_string(), rev })
}

/// A whole number from 1, written without a sign or a leading zero.
fn whole(text: &str) -> Option<u64> {
    let plain = text.bytes().all(|b| b.is_ascii_digit()) && !text.starts_with('0');
    if plain { text.parse().ok() } else { None }
}

/// A stage's name is part of a file's name: lowercase letters, digits and `-`.
pub fn is_stage(text: &str) -> bool {
    let ends = |b: Option<&u8>| b.is_some_and(u8::is_ascii_alphanumeric);
    ends(text.as_bytes().first())
        && ends(text.as_bytes().last())
        && text.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The files of a case's `handoffs/` that should be manifests.
pub fn files(root: &Path, case: &str) -> Vec<String> {
    let names = file_names(&root.join("cases").join(case).join("handoffs"));
    names.into_iter().filter(|name| name.ends_with(".json")).map(|name| format!("handoffs/{name}")).collect()
}

/// The manifests of a case in the order of their stages and revisions, without `skip`.
pub fn read_all(root: &Path, case: &str, skip: Option<&str>, problems: &mut Vec<Problem>) -> Vec<Manifest> {
    let files = files(root, case).into_iter().filter(|file| Some(file.as_str()) != skip);
    let mut all: Vec<Manifest> = files.filter_map(|file| read_file(root, case, &file, problems)).collect();
    all.sort_by(|a, b| (a.number, a.rev, &a.file).cmp(&(b.number, b.rev, &b.file)));
    all
}

fn read_file(root: &Path, case: &str, file: &str, problems: &mut Vec<Problem>) -> Option<Manifest> {
    let rel = format!("cases/{case}/{file}");
    let Some(name) = file.strip_prefix("handoffs/").and_then(|name| name.strip_suffix(".json")).and_then(name_of) else {
        problems.push(Problem::new(rel, "file", "must be named N-STAGE.json or N-STAGE.rK.json"));
        return None;
    };
    let bytes = match std::fs::read(root.join(&rel)) {
        Ok(bytes) => bytes,
        Err(e) => {
            problems.push(Problem::new(rel, "file", format!("cannot be read ({})", e.kind())));
            return None;
        }
    };
    // The digest is of the very bytes that are read.
    match serde_json::from_slice(&bytes) {
        Ok(Value::Object(top)) => read(&top, case, file, &name, hash::sha256(&bytes), problems),
        Ok(_) => {
            problems.push(Problem::new(rel, "file", "must be a JSON object"));
            None
        }
        Err(e) => {
            problems.push(Problem::new(rel, "file", format!("not valid JSON ({e})")));
            None
        }
    }
}

/// The manifest in `top`, or None with every problem of its form.
pub fn read(top: &Object, case: &str, file: &str, name: &Name, sha256: String, problems: &mut Vec<Problem>) -> Option<Manifest> {
    let rel = format!("cases/{case}/{file}");
    let mut sink = Sink::new(&rel, problems);
    let sink = &mut sink;
    reader::no_other_fields(top, &FIELDS, "", sink);
    reader::word(top, "format", "", &[(FORMAT, ())], sink);
    as_named(top, "case", &Value::from(case), "the folder", sink);
    as_named(top, "stage", &Value::from(name.stage.as_str()), "the file's name", sink);
    as_named(top, "rev", &Value::from(name.rev), "the file's name", sink);
    let by = reader::text_not_blank(top, "by", "", sink);
    let made = reader::present(top, "made", "", sink).and_then(|v| reader::as_date(v, "made", sink));
    let supersedes = match top.get("supersedes_manifest_sha256") {
        None => None,
        Some(value) => as_sha256(value, "supersedes_manifest_sha256", sink),
    };
    match (top.contains_key("supersedes_manifest_sha256"), name.rev) {
        (true, 1) => sink.add("supersedes_manifest_sha256", "revision 1 replaces nothing"),
        (false, 2..) => sink.add("supersedes_manifest_sha256", "missing"),
        _ => {}
    }
    let upstream = reader::entries(top, "upstream", "", sink, read_upstream);
    let carries = reader::entries(top, "carries", "", sink, read_carried);
    let claims = reader::entries(top, "claims", "", sink, read_claim);
    let obligations = reader::entries(top, "obligations", "", sink, read_obligation);
    if carries.as_ref().is_some_and(Vec::is_empty) {
        sink.add("carries", "is empty, a handoff carries at least one file");
    }
    once(upstream.iter().flatten().map(|one| one.stage.as_str()), "upstream", "stage", sink);
    once(carries.iter().flatten().map(|one| one.path.as_str()), "carries", "path", sink);
    once(claims.iter().flatten().map(|one| one.id.as_str()), "claims", "id", sink);
    once(obligations.iter().flatten().map(|one| one.id.as_str()), "obligations", "id", sink);
    if let Some(pack) = top.get("pack") {
        read_pack(pack, sink);
    }
    if sink.added() > 0 {
        return None;
    }
    Some(Manifest {
        file: file.to_string(),
        sha256,
        number: name.number,
        stage: name.stage.clone(),
        rev: name.rev,
        by: by?,
        made: made?,
        supersedes,
        upstream: upstream?,
        carries: carries?,
        claims: claims?,
        obligations: obligations?,
    })
}

fn as_named(top: &Object, key: &str, wanted: &Value, by: &str, sink: &mut Sink) {
    if let Some(found) = reader::present(top, key, "", sink).filter(|found| *found != wanted) {
        let plain = wanted.as_str().map_or_else(|| wanted.to_string(), str::to_string);
        sink.add(key, format!("must be {plain}, as {by}, found {}", shown(found)));
    }
}

fn once<'a>(values: impl Iterator<Item = &'a str>, list: &str, key: &str, sink: &mut Sink) {
    let mut seen = Vec::new();
    for (i, value) in values.enumerate() {
        if seen.contains(&value) {
            sink.add(format!("{list}[{i}].{key}"), format!("{value:?} is there twice"));
        }
        seen.push(value);
    }
}

fn as_sha256(value: &Value, field: &str, sink: &mut Sink) -> Option<String> {
    let found = value.as_str().filter(|text| hash::is_sha256(text));
    if found.is_none() {
        sink.add(field, format!("must be a SHA-256 of 64 lowercase hex characters, found {}", shown(value)));
    }
    found.map(str::to_string)
}

fn sha256_at(map: &Object, key: &str, here: &str, sink: &mut Sink) -> Option<String> {
    as_sha256(reader::present(map, key, here, sink)?, &at(here, key), sink)
}

fn read_upstream(map: &Object, here: &str, sink: &mut Sink) -> Option<Upstream> {
    reader::no_other_fields(map, &["stage", "rev", "manifest_sha256"], here, sink);
    let stage = reader::text_not_blank(map, "stage", here, sink);
    let rev = reader::present(map, "rev", here, sink).and_then(|v| reader::as_count(v, &at(here, "rev"), 1, sink));
    let sha256 = sha256_at(map, "manifest_sha256", here, sink);
    Some(Upstream { stage: stage?, rev: rev?, sha256: sha256? })
}

fn read_carried(map: &Object, here: &str, sink: &mut Sink) -> Option<Carried> {
    reader::no_other_fields(map, &["path", "sha256", "bytes"], here, sink);
    let path = reader::text_not_blank(map, "path", here, sink);
    let sha256 = sha256_at(map, "sha256", here, sink);
    let bytes = reader::present(map, "bytes", here, sink).and_then(|v| reader::as_count(v, &at(here, "bytes"), 0, sink));
    Some(Carried { path: path?, sha256: sha256?, bytes: bytes? })
}

fn read_claim(map: &Object, here: &str, sink: &mut Sink) -> Option<Claim> {
    reader::no_other_fields(map, &["id", "hypothesis", "kind", "from"], here, sink);
    let id = reader::text_not_blank(map, "id", here, sink);
    let hypothesis = reader::text_not_blank(map, "hypothesis", here, sink);
    let kind = reader::word(map, "kind", here, &CLAIM_KINDS, sink);
    let from = reader::list_of_text(map, "from", here, sink);
    if from.as_ref().is_some_and(Vec::is_empty) {
        sink.add(at(here, "from"), "is empty, a claim rests on a file");
    }
    Some(Claim { id: id?, hypothesis: hypothesis?, kind: kind?, from: from? })
}

fn read_obligation(map: &Object, here: &str, sink: &mut Sink) -> Option<Obligation> {
    reader::no_other_fields(map, &["id", "kind", "opened_by", "state", "text_sha256", "text", "met_by"], here, sink);
    let id = reader::text_not_blank(map, "id", here, sink);
    let kind = reader::text_not_blank(map, "kind", here, sink);
    let opened_by = reader::text_not_blank(map, "opened_by", here, sink);
    let state = reader::word(map, "state", here, &STATES, sink);
    let text_sha256 = sha256_at(map, "text_sha256", here, sink);
    let text = map.get("text").and_then(|v| reader::as_text_not_blank(v, &at(here, "text"), sink));
    if let (Some(text), Some(sha256)) = (&text, &text_sha256)
        && hash::sha256(text.as_bytes()) != *sha256
    {
        sink.add(at(here, "text"), "does not have the digest in text_sha256");
    }
    let met_by = match (state, map.contains_key("met_by")) {
        (Some(Owed::Met), _) => reader::text_not_blank(map, "met_by", here, sink),
        (Some(_), true) => {
            sink.add(at(here, "met_by"), "only an obligation that is met has it");
            None
        }
        _ => None,
    };
    Some(Obligation { id: id?, kind: kind?, opened_by: opened_by?, state: state?, text_sha256: text_sha256?, text, met_by })
}

/// What a package made outside the books is known by. `ea` checks the form alone.
fn read_pack(value: &Value, sink: &mut Sink) {
    let Some(map) = reader::as_object(value, "pack", sink) else { return };
    reader::no_other_fields(map, &["image_sha256", "state_root", "policy_sha256"], "pack", sink);
    sha256_at(map, "image_sha256", "pack", sink);
    sha256_at(map, "policy_sha256", "pack", sink);
    if let Some(root) = reader::present(map, "state_root", "pack", sink)
        && !root.as_str().and_then(|text| text.strip_prefix("sha256-")).is_some_and(hash::is_sha256)
    {
        sink.add("pack.state_root", format!("must be sha256- and 64 lowercase hex characters, found {}", shown(root)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_gives_the_place_the_stage_and_the_revision() {
        let name = |number, stage: &str, rev| Some(Name { number, stage: stage.to_string(), rev });
        assert_eq!(name_of("2-model"), name(2, "model", 1));
        assert_eq!(name_of("2-model.r1"), name(2, "model", 1));
        assert_eq!(name_of("12-trial-run.r10"), name(12, "trial-run", 10));
        for wrong in
            ["model", "0-model", "02-model", "+2-model", "2-", "2-Model", "2-model-", "2-model.2", "2-model.r0", "2-model.r", "-model"]
        {
            assert_eq!(name_of(wrong), None, "{wrong}");
        }
    }
}
