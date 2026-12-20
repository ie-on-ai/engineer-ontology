//! `ea handoff export CASE --ceg`: a closed case and its handoffs as a `ceg-source-1` document,
//! for a tool outside `ea` that weighs evidence. The format takes JSON as well as YAML, so this
//! is JSON. `ea` reads nothing back from it and knows nothing of the tool.

use crate::handoff::{self, Judged};
use crate::model::{Case, ClaimKind, Owed, Verdict};
use serde_json::{Map, Value, json};

/// The two kinds of obligation with a meaning of their own here. Any other kind is a caveat.
const SPEAKS_AGAINST: &str = "opposition";
const OWES_A_FILE: &str = "evidence";
/// The longest name and the longest label the format takes, in UTF-16 units.
const NAME: usize = 512;
const LABEL: usize = 2000;

/// The document as it grows. A file is named the first time something rests on it, since the
/// other side looks each one up and stops at one it does not have.
#[derive(Default)]
struct Document {
    concepts: Map<String, Value>,
    evidence: Map<String, Value>,
    relations: Vec<Value>,
    bindings: Vec<Value>,
    requirements: Vec<String>,
}

impl Document {
    /// Something the case says, for, against or with a caveat.
    fn concept(&mut self, case: &str, how: &str, name: &str, said: Value) {
        self.concepts.insert(name.to_string(), said);
        self.relations.push(json!({"from": case, "type": how, "to": name}));
    }

    fn need(&mut self, name: &str) {
        if !self.requirements.iter().any(|known| known == name) {
            self.requirements.push(name.to_string());
        }
    }

    /// The file that `concept` rests on, and the need it meets.
    fn rests_on(&mut self, concept: &str, file: &str, need: &str, from: &str) -> Result<(), String> {
        let known = self.evidence.iter().find(|(_, one)| one["source"] == file).map(|(alias, _)| alias.clone());
        let alias = match known {
            Some(alias) => alias,
            None => {
                let alias = format!("file-{}", self.evidence.len() + 1);
                self.evidence.insert(alias.clone(), json!({"source": fits(file, file, NAME, "name")?}));
                alias
            }
        };
        let binding =
            json!({"concept": concept, "evidence": alias, "requirements": [need], "provenance": fits(from, from, LABEL, "label")?});
        if !self.bindings.contains(&binding) {
            self.bindings.push(binding);
        }
        self.need(need);
        Ok(())
    }
}

/// The document of a done case whose handoffs are in order, or why there is none.
pub fn document(case: &Case, judged: &Judged) -> Result<Value, String> {
    let Some(last) = judged.manifests.last() else {
        return Err(format!("cases/{} has no handoffs", case.id));
    };
    let mut document = Document::default();
    let root = format!("case:{}", name(&case.id)?);
    document.concepts.insert(root.clone(), json!({"label": label("the title", &case.title)?}));
    let latest = handoff::latest(&judged.manifests);

    for hypothesis in &case.hypotheses {
        let id = name(&hypothesis.id)?;
        let Some(verdict) = case.verdicts.iter().find(|one| one.hypothesis == hypothesis.id).map(|one| one.verdict) else {
            return Err(format!("{id} has no verdict"));
        };
        let how = match verdict {
            Verdict::Supported => "supports",
            Verdict::Rejected => "opposes",
            Verdict::CannotTell => "qualifies",
        };
        let concept = format!("hypothesis:{id}");
        let said = label(id, &format!("{id} ({}): {}", verdict.plain(), hypothesis.statement))?;
        document.concept(&root, how, &concept, json!({"label": said}));
        for (manifest, claim) in latest.iter().flat_map(|one| one.claims.iter().map(move |claim| (one, claim))) {
            if claim.hypothesis != hypothesis.id {
                continue;
            }
            // The kind is part of the need, so a predicted file never meets a need for a measured one.
            let need = format!("{concept}:{}", word(claim.kind));
            for path in &claim.from {
                let from = format!("{} in {}, sha256 {}", claim.id, manifest.file, handoff::sha256_of(&judged.manifests, manifest, path));
                document.rests_on(&concept, path, &need, &from)?;
            }
        }
    }

    for (manifest, owed) in handoff::standing(&latest) {
        let id = name(&owed.id)?;
        let concept = format!("obligation:{id}");
        let how = match (owed.state, owed.kind.as_str()) {
            (Owed::Met, _) => "permits",
            (_, SPEAKS_AGAINST) => "opposes",
            _ => "qualifies",
        };
        let state = match owed.state {
            Owed::Open => "open",
            Owed::Carried => "carried",
            Owed::Met => "met",
        };
        let text = owed.text.as_deref().unwrap_or("(text not in the manifest)");
        let note = format!("{}, opened by {}, {state} in {}, text sha256 {}", owed.kind, owed.opened_by, manifest.file, owed.text_sha256);
        let said = json!({"label": label(id, &format!("{id}: {text}"))?, "note": label(id, &note)?});
        document.concept(&root, how, &concept, said);
        match (&owed.met_by, owed.kind.as_str()) {
            (Some(file), _) => {
                let from = format!("{id} in {}, sha256 {}", manifest.file, handoff::sha256_of(&judged.manifests, manifest, file));
                document.rests_on(&concept, file, &concept, &from)?;
            }
            // What is still to be shown has nothing to rest on, and the need for it stays open.
            (None, OWES_A_FILE) => document.need(&concept),
            // A caveat stands in the last manifest, and that is the file that says so.
            (None, _) => {
                let from = format!("{id} in {}, sha256 {}", last.file, last.sha256);
                document.rests_on(&concept, &last.file, &concept, &from)?;
            }
        }
    }

    Ok(json!({
        "format": "ceg-source-1",
        "concepts": document.concepts,
        "evidence": document.evidence,
        "relations": document.relations,
        "bindings": document.bindings,
        "requirements": document.requirements,
    }))
}

fn word(kind: ClaimKind) -> &'static str {
    crate::load::handoff::CLAIM_KINDS.iter().find(|(_, one)| *one == kind).map_or("", |(word, _)| word)
}

/// An id as the format takes it. One that does not fit is refused: under another name nobody
/// would find it again.
fn name(id: &str) -> Result<&str, String> {
    if id.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return Err(format!("{id} has a space in it, and the format takes no such name"));
    }
    // Room for the longest word that is put before and after an id.
    fits(id, id, NAME - 32, "name")?;
    Ok(id)
}

/// A text on one line, as the format wants it. One that is too long is refused and never cut: a
/// caveat may stand at its end.
fn label(whose: &str, text: &str) -> Result<String, String> {
    let spaced = text.replace(char::is_control, " ");
    let line = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    fits(whose, &line, LABEL, "label").map(|_| line.clone())
}

fn fits<'a>(whose: &str, text: &'a str, most: usize, what: &str) -> Result<&'a str, String> {
    match text.encode_utf16().count() {
        n if n <= most => Ok(text),
        _ if what == "label" => Err(format!("what {whose} says is longer than the {most} characters the format takes")),
        _ => Err(format!("{whose} is longer than the {most} characters the format takes")),
    }
}
