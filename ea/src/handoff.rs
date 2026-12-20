//! `ea handoff`: what one stage of a case handed to the next. The manifests of a case are judged
//! against each other, the files they carry and the case; and a manifest is written from the
//! folder beside it.

use crate::desk;
use crate::hash;
use crate::load::handoff::{FORMAT, Name, is_stage, name_of, read, read_all};
use crate::model::{Case, ClaimKind, Manifest, Obligation, Owed, Repo, Upstream};
use crate::problem::Problem;
use crate::{blocks, clock};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::Path;

/// A digest as a problem shows it.
fn short(sha256: &str) -> &str {
    sha256.get(..12).unwrap_or(sha256)
}

/// Whether `text` names `id` as a word of its own: `OB-3` is not in `OB-31`.
fn names(text: &str, id: &str) -> bool {
    let part = |b: Option<&u8>| b.is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'-' || *b == b'_');
    text.match_indices(id).any(|(i, _)| !part(text.as_bytes()[..i].last()) && !part(text.as_bytes().get(i + id.len())))
}

// ---- files ----

/// Every file under a folder of the case, by its path from the case and whether it is a link, in
/// order. What the Finder leaves behind is no file of anyone's.
fn files_under(case_dir: &Path, folder: &str) -> Vec<(String, bool)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(case_dir.join(folder)).into_iter().flatten().filter_map(Result::ok) {
        let path = format!("{folder}/{}", entry.file_name().to_string_lossy());
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => found.extend(files_under(case_dir, &path)),
            Ok(_) if entry.file_name() == ".DS_Store" => {}
            kind => found.push((path, kind.is_ok_and(|kind| kind.is_symlink()))),
        }
    }
    found.sort();
    found
}

/// Whether the file, or a folder on the way to it from the case, is a link.
fn is_a_link(case_dir: &Path, file: &str) -> bool {
    let mut path = case_dir.to_path_buf();
    Path::new(file).components().any(|part| {
        path.push(part);
        path.symlink_metadata().is_ok_and(|found| found.file_type().is_symlink())
    })
}

// ---- what the check asks ----

/// The manifests of one case, read and judged.
pub struct Judged {
    pub case: String,
    pub status: &'static str,
    pub manifests: Vec<Manifest>,
    pub problems: Vec<Problem>,
}

/// The handoffs of a done case.
pub fn of_done(root: &Path, case: &Case) -> Judged {
    let hypotheses = case.hypotheses.iter().map(|one| one.id.clone()).collect();
    let mut judged = judge(root, &case.id, "done", hypotheses);
    // With a manifest unread, the last one may not be the last.
    if judged.problems.is_empty() {
        judged.problems = close(case, &judged.manifests);
    }
    judged
}

/// The handoffs of every case that has some, done or not, or of the one case asked for.
pub fn of_all(repo: &Repo, asked: Option<&str>) -> Vec<Judged> {
    let wanted = |folder: &str| asked.is_none_or(|asked| asked == folder);
    let mut all: Vec<Judged> = repo.cases.iter().filter(|case| wanted(&case.id)).map(|case| of_done(&repo.root, case)).collect();
    for (folder, status) in repo.in_progress.iter().filter(|(folder, _)| wanted(folder)) {
        all.push(judge(&repo.root, folder, status.word(), hypotheses_at_work(&repo.root, folder)));
    }
    all.retain(|one| !one.manifests.is_empty() || !one.problems.is_empty());
    all.sort_by(|a, b| a.case.cmp(&b.case));
    all
}

/// The ids of the hypotheses of an unfinished case, whose file is free but for its status.
fn hypotheses_at_work(root: &Path, case: &str) -> Vec<String> {
    let text = std::fs::read_to_string(root.join("cases").join(case).join("case.json")).unwrap_or_default();
    let value: Value = serde_json::from_str(&text).unwrap_or_default();
    let listed = value["hypotheses"].as_array().into_iter().flatten();
    listed.filter_map(|one| one["id"].as_str().map(str::to_string)).collect()
}

fn judge(root: &Path, case: &str, status: &'static str, hypotheses: Vec<String>) -> Judged {
    let mut problems = Vec::new();
    let manifests = read_all(root, case, None, &mut problems);
    let all_read = problems.is_empty();
    let mut say = |manifest: &Manifest, field: String, what: String| {
        problems.push(Problem::new(format!("cases/{case}/{}", manifest.file), field, what));
    };
    for manifest in &manifests {
        carried(root, case, manifest, &mut say);
    }
    // A manifest that did not read would be missed by those that name it: one mistake, one line.
    if all_read && places(&manifests, &mut say) {
        for manifest in &manifests {
            let all = All(&manifests);
            let revision = revision_before(all, manifest, &mut say);
            let Some(upstream) = chain(all, manifest, &mut say) else { continue };
            // One that was replaced is history: what it got wrong is for the next one to mend.
            if !all.is_latest(manifest) {
                continue;
            }
            if let Ok(before) = revision {
                obligations(manifest, &upstream, before, &mut say);
            }
            claims(all, manifest, &hypotheses, &mut say);
        }
    }
    Judged { case: case.to_string(), status, manifests, problems }
}

type Say<'a> = dyn FnMut(&Manifest, String, String) + 'a;

/// The manifests of a case, in the order of their stages and revisions.
#[derive(Clone, Copy)]
struct All<'a>(&'a [Manifest]);

impl<'a> All<'a> {
    fn find(self, stage: &str, rev: u64) -> Option<&'a Manifest> {
        self.0.iter().find(|one| one.stage == stage && one.rev == rev)
    }

    fn latest(self, stage: &str) -> Option<&'a Manifest> {
        self.0.iter().filter(|one| one.stage == stage).max_by_key(|one| one.rev)
    }

    fn is_latest(self, manifest: &Manifest) -> bool {
        self.latest(&manifest.stage).is_some_and(|latest| latest.rev == manifest.rev)
    }

    /// The manifest an entry of `upstream` names, when its digest is the one named.
    fn named(self, upstream: &Upstream) -> Option<&'a Manifest> {
        self.find(&upstream.stage, upstream.rev).filter(|one| one.sha256 == upstream.sha256)
    }

    /// The manifest and every one it was built on, directly or through another.
    fn behind(self, manifest: &'a Manifest) -> Vec<&'a Manifest> {
        let mut found = vec![manifest];
        let mut next = 0;
        while next < found.len() {
            for one in found[next].upstream.iter().filter_map(|upstream| self.named(upstream)) {
                if !found.iter().any(|known| known.file == one.file) {
                    found.push(one);
                }
            }
            next += 1;
        }
        found
    }
}

/// Every file a manifest carries is there as it was, and every file in its folder is carried.
fn carried(root: &Path, case: &str, manifest: &Manifest, say: &mut Say) {
    let case_dir = root.join("cases").join(case);
    for (i, file) in manifest.carries.iter().enumerate() {
        let path = &file.path;
        let here = |key: &str| format!("carries[{i}].{key}");
        if let Some(what) = desk::not_a_file_of(root, case, path) {
            say(manifest, here("path"), what);
            continue;
        }
        if is_a_link(&case_dir, path) {
            say(manifest, here("path"), format!("{path} is a link; carry the file itself"));
            continue;
        }
        match hash::file_sha256(&case_dir.join(path)) {
            Err(e) => say(manifest, here("path"), format!("{path} cannot be read ({})", e.kind())),
            Ok((bytes, _)) if bytes != file.bytes => {
                say(manifest, here("bytes"), format!("{path} has {bytes} bytes, not {}", file.bytes));
            }
            Ok((_, sha256)) if sha256 != file.sha256 => {
                let what = format!("{path} has changed: {} in the manifest, {} in the file", short(&file.sha256), short(&sha256));
                say(manifest, here("sha256"), what);
            }
            Ok(_) => {}
        }
    }
    for (path, _) in files_under(&case_dir, manifest.folder()) {
        if !manifest.carries.iter().any(|file| file.path == path) {
            say(manifest, "carries".to_string(), format!("{path} is in the folder and is not carried"));
        }
    }
}

/// Each stage has one number and each number one stage, and no revision is there twice. False
/// when not: then nothing can be said of what comes before what.
fn places(manifests: &[Manifest], say: &mut Say) -> bool {
    let mut fine = true;
    for (i, manifest) in manifests.iter().enumerate() {
        let fault = manifests[..i].iter().find_map(|before| {
            let (stage, rev, number) = (&manifest.stage, manifest.rev, manifest.number);
            match (before.stage == *stage, before.number == number) {
                (true, _) if before.rev == rev => Some(format!("revision {rev} of {stage} is in {} too", before.file)),
                (true, false) => Some(format!("{stage} has the number {} in {}", before.number, before.file)),
                (false, true) => Some(format!("{number} is the number of {} too", before.stage)),
                _ => None,
            }
        });
        if let Some(what) = fault {
            say(manifest, "file".to_string(), what);
            fine = false;
        }
    }
    fine
}

/// The revision before, which a later one names by its digest. An error when it is not that one.
fn revision_before<'a>(all: All<'a>, manifest: &Manifest, say: &mut Say) -> Result<Option<&'a Manifest>, ()> {
    let Some(rev) = manifest.rev.checked_sub(1).filter(|rev| *rev > 0) else { return Ok(None) };
    let Some(before) = all.find(&manifest.stage, rev) else {
        say(manifest, "file".to_string(), format!("no revision {rev} of {} before it", manifest.stage));
        return Err(());
    };
    let named = manifest.supersedes.as_deref().unwrap_or_default();
    if named != before.sha256 {
        let what = format!("is {}, and {} is {}", short(named), before.file, short(&before.sha256));
        say(manifest, "supersedes_manifest_sha256".to_string(), what);
        return Err(());
    }
    Ok(Some(before))
}

/// The manifests named upstream, in the order of their stages; None when one of them is not the
/// manifest that was named. One that was replaced since is said, and still read.
fn chain<'a>(all: All<'a>, manifest: &Manifest, say: &mut Say) -> Option<Vec<&'a Manifest>> {
    let mut found = Vec::new();
    for (i, upstream) in manifest.upstream.iter().enumerate() {
        let here = format!("upstream[{i}]");
        let Upstream { stage, rev, sha256 } = upstream;
        let latest = all.latest(stage);
        if latest.is_some_and(|latest| latest.number >= manifest.number) {
            say(manifest, here, format!("{stage} does not come before {}", manifest.stage));
            continue;
        }
        let (Some(latest), Some(one)) = (latest, all.find(stage, *rev)) else {
            say(manifest, here, format!("no revision {rev} of {stage} in handoffs/"));
            continue;
        };
        if one.sha256 != *sha256 {
            say(
                manifest,
                here,
                format!("names revision {rev} of {stage} as {}, and {} is {}", short(sha256), one.file, short(&one.sha256)),
            );
            continue;
        }
        if latest.rev > *rev && all.is_latest(manifest) {
            let (old, new) = (short(sha256), short(&latest.sha256));
            say(manifest, here, format!("names revision {rev} of {stage} ({old}), and the latest is revision {} ({new})", latest.rev));
        }
        found.push(one);
    }
    found.sort_by_key(|one| one.number);
    (found.len() == manifest.upstream.len()).then_some(found)
}

/// What stands on each obligation before a manifest: as the last of `before` that has it says.
pub fn standing<'a>(before: &[&'a Manifest]) -> Vec<(&'a Manifest, &'a Obligation)> {
    let mut found: Vec<(&Manifest, &Obligation)> = Vec::new();
    for manifest in before {
        for one in &manifest.obligations {
            match found.iter_mut().find(|(_, known)| known.id == one.id) {
                Some(known) => *known = (manifest, one),
                None => found.push((manifest, one)),
            }
        }
    }
    found
}

/// Nothing owed is dropped or reworded on the way, and nothing is met by a file that is not there.
fn obligations(manifest: &Manifest, upstream: &[&Manifest], before: Option<&Manifest>, say: &mut Say) {
    // Upstream has the last word, so that a revision can restore what the one before reworded.
    let all_before: Vec<&Manifest> = before.into_iter().chain(upstream.iter().copied()).collect();
    let standing = standing(&all_before);
    for (from, owed) in &standing {
        if owed.state != Owed::Met && !manifest.obligations.iter().any(|one| one.id == owed.id) {
            let what = format!("{} is not met in {}, and is missing here", owed.id, from.file);
            say(manifest, "obligations".to_string(), what);
        }
    }
    for (i, one) in manifest.obligations.iter().enumerate() {
        let here = |key: &str| format!("obligations[{i}].{key}");
        let known = standing.iter().find(|(_, owed)| owed.id == one.id);
        match known {
            Some((from, owed)) => {
                for (key, same, what) in [
                    ("text_sha256", one.text_sha256 == owed.text_sha256, "text"),
                    ("kind", one.kind == owed.kind, "kind"),
                    ("opened_by", one.opened_by == owed.opened_by, "opener"),
                ] {
                    if !same {
                        say(manifest, here(key), format!("{} has another {what} than in {}", one.id, from.file));
                    }
                }
            }
            None if one.opened_by != manifest.stage => {
                say(manifest, here("opened_by"), format!("{}, and no manifest named upstream has {}", one.opened_by, one.id));
            }
            None => {}
        }
        let Some(met_by) = &one.met_by else { continue };
        let met_before = all_before.iter().flat_map(|from| &from.obligations).any(|o| o.id == one.id && o.met_by.as_ref() == Some(met_by));
        if !met_before && !manifest.carries.iter().any(|file| file.path == *met_by) {
            say(manifest, here("met_by"), format!("{met_by:?} is not a file this manifest carries"));
        }
    }
}

/// Each claim is on a hypothesis of the case and rests on files handed over, and a measured one
/// not on what its maker predicted or made up.
fn claims(all: All, manifest: &Manifest, hypotheses: &[String], say: &mut Say) {
    let behind = all.behind(manifest);
    for (i, claim) in manifest.claims.iter().enumerate() {
        if !hypotheses.contains(&claim.hypothesis) {
            say(manifest, format!("claims[{i}].hypothesis"), format!("{} is not a hypothesis of this case", claim.hypothesis));
        }
        for (j, path) in claim.from.iter().enumerate() {
            let here = format!("claims[{i}].from[{j}]");
            let Some(file) = behind.iter().flat_map(|one| &one.carries).find(|file| file.path == *path) else {
                say(manifest, here, format!("{path:?} is not a file this manifest or an upstream one carries"));
                continue;
            };
            if claim.kind != ClaimKind::Measured {
                continue;
            }
            if let Some((maker, how)) = not_measured(all, &file.sha256) {
                say(manifest, here, format!("a measured claim cannot rest on {path}, which is {how} in {}", maker.file));
            }
        }
    }
}

/// The maker of a file that it did not measure, and what the file is instead. The maker is the
/// first manifest that carries a file of this digest, so a copy under another name is the same
/// file. What the maker claims from the file says what it is, else what the maker claims at all.
fn not_measured<'a>(all: All<'a>, sha256: &str) -> Option<(&'a Manifest, &'static str)> {
    let maker = all.0.iter().find(|one| one.carries.iter().any(|file| file.sha256 == sha256))?;
    let is_it = |path: &String| maker.carries.iter().any(|file| file.path == *path && file.sha256 == sha256);
    let mut kinds: Vec<ClaimKind> = maker.claims.iter().filter(|claim| claim.from.iter().any(is_it)).map(|claim| claim.kind).collect();
    if kinds.is_empty() {
        kinds = maker.claims.iter().map(|claim| claim.kind).collect();
    }
    if kinds.contains(&ClaimKind::Measured) {
        return None;
    }
    [(ClaimKind::DemoFixture, "made up"), (ClaimKind::Predicted, "predicted")]
        .into_iter()
        .find(|(kind, _)| kinds.contains(kind))
        .map(|(_, how)| (maker, how))
}

// ---- the close ----

/// What a done case asks of its last handoff: that it names every other stage, and that what it
/// leaves unmet is in sight.
fn close(case: &Case, manifests: &[Manifest]) -> Vec<Problem> {
    let Some(last) = manifests.last() else { return Vec::new() };
    let file = format!("cases/{}/{}", case.id, last.file);
    let mut problems = Vec::new();
    let mut missed = BTreeSet::new();
    for one in manifests {
        if one.stage != last.stage && !last.upstream.iter().any(|upstream| upstream.stage == one.stage) && missed.insert(&one.stage) {
            let latest = All(manifests).latest(&one.stage).unwrap_or(one);
            let what = format!("the case is done and its last handoff does not name {} ({})", one.stage, latest.file);
            problems.push(Problem::new(&file, "upstream", what));
        }
    }
    for (i, one) in last.obligations.iter().enumerate().filter(|(_, one)| one.state != Owed::Met) {
        if !in_open_items(case, &one.id) && points_naming(case, &one.id).is_empty() {
            let what = format!("the case is done and {} is not met; put it in open_items or in a question of the desk", one.id);
            problems.push(Problem::new(&file, format!("obligations[{i}]"), what));
        }
    }
    problems
}

/// Whether an entry of the case's `open_items` names the obligation, in any of its texts.
fn in_open_items(case: &Case, id: &str) -> bool {
    fn within(value: &Value, id: &str) -> bool {
        match value {
            Value::String(text) => names(text, id),
            Value::Array(items) => items.iter().any(|item| within(item, id)),
            Value::Object(map) => map.values().any(|value| within(value, id)),
            _ => false,
        }
    }
    case.more.iter().any(|(name, value)| name == "open_items" && within(value, id))
}

/// The points of the case's desk whose question names the obligation: the point, who decided it
/// and when a person did.
fn points_naming(case: &Case, id: &str) -> Vec<Value> {
    let points = case.desk.iter().flat_map(|desk| &desk.points).filter(|point| names(&point.say, id));
    points
        .map(|point| {
            let by = match desk::kind_of(case, point) {
                desk::Kind::Yours => "person",
                desk::Kind::Agents => "agent",
                desk::Kind::Asks => "nobody",
            };
            json!({"id": point.id, "decided_by": by, "at": desk::standing_on(&case.decisions, &point.id).map(|decision| &decision.at)})
        })
        .collect()
}

// ---- what an export asks ----

/// The manifests that stand: the latest revision of each stage, in the order of the stages.
pub fn latest(manifests: &[Manifest]) -> Vec<&Manifest> {
    manifests.iter().filter(|one| All(manifests).is_latest(one)).collect()
}

/// The digest of a file that a manifest names, as it or the manifests behind it carry it.
pub fn sha256_of<'a>(manifests: &'a [Manifest], manifest: &'a Manifest, path: &str) -> &'a str {
    let behind = All(manifests).behind(manifest);
    let carried = behind.into_iter().flat_map(|one| &one.carries).find(|file| file.path == path);
    carried.map_or("", |file| &file.sha256)
}

// ---- as data ----

/// What was judged, for a gate outside `ea`: the digest of every manifest, and where what is
/// still owed stands.
pub fn as_data(repo: &Repo, judged: &[Judged]) -> Value {
    let cases: Vec<Value> = judged.iter().map(|one| case_as_data(repo, one)).collect();
    let problem = |one: &Problem| json!({"file": one.file, "field": one.field, "what": one.what});
    let problems: Vec<Value> = sorted_problems(judged).iter().map(problem).collect();
    json!({"ok": problems.is_empty(), "problems": problems, "cases": cases})
}

pub fn sorted_problems(judged: &[Judged]) -> Vec<Problem> {
    let mut problems: Vec<Problem> = judged.iter().flat_map(|one| one.problems.clone()).collect();
    frame::problem::sort_dedup(&mut problems);
    problems
}

fn case_as_data(repo: &Repo, judged: &Judged) -> Value {
    let rel = |manifest: &Manifest| format!("cases/{}/{}", judged.case, manifest.file);
    let manifest = |one: &Manifest| {
        json!({"file": rel(one), "stage": one.stage, "rev": one.rev, "latest": All(&judged.manifests).is_latest(one),
               "by": one.by, "made": one.made, "sha256": one.sha256})
    };
    let case = repo.cases.iter().find(|case| case.id == judged.case);
    let owed = |one: &Obligation| {
        json!({"id": one.id, "kind": one.kind, "opened_by": one.opened_by, "text_sha256": one.text_sha256,
               "open_item": case.is_some_and(|case| in_open_items(case, &one.id)),
               "points": case.map(|case| points_naming(case, &one.id)).unwrap_or_default()})
    };
    let last = judged.manifests.last();
    let unmet = last.iter().flat_map(|last| &last.obligations).filter(|one| one.state != Owed::Met);
    json!({
        "case": judged.case, "status": judged.status,
        "manifests": judged.manifests.iter().map(manifest).collect::<Vec<Value>>(),
        "last": last.map(rel),
        "unmet": unmet.map(owed).collect::<Vec<Value>>(),
    })
}

// ---- writing ----

/// Why nothing was written: a refusal in words, with its exit code, or faults of the manifests.
pub enum NotWritten {
    Refused(u8, String),
    Faults(Vec<Problem>),
}

/// The manifest that stands when the writing is done.
pub struct Written {
    pub file: String,
    pub sha256: String,
    /// False when the file already said all of it.
    pub changed: bool,
}

/// Writes the manifest of a stage's latest revision, or of the next one, from the folder beside
/// it. What the stage says of its own work is kept; `ea` adds no claim and meets no obligation.
pub fn write(root: &Path, case: &str, stage: &str, by: Option<&str>, new_rev: bool) -> Result<Written, NotWritten> {
    let refuse = |why: String| Err(NotWritten::Refused(1, why));
    if !is_stage(stage) {
        return Err(NotWritten::Refused(2, format!("a stage's name is lowercase letters, digits and -, found {stage:?}")));
    }
    let case_rel = format!("cases/{case}");
    let case_dir = root.join(&case_rel);
    let target = target(root, case, stage, new_rev)?;
    let mut problems = Vec::new();
    let others = read_all(root, case, Some(&target.file), &mut problems);
    if !problems.is_empty() {
        return Err(NotWritten::Faults(problems));
    }
    if let Some(one) = others.iter().find(|one| one.upstream.iter().any(|up| up.stage == stage && up.rev == target.name.rev)) {
        let next = format!("{case_rel}/handoffs/{}-{stage}.r{}/", target.name.number, target.name.rev + 1);
        return refuse(format!("{case_rel}/{} names this manifest; put what changed in {next} and add --new-rev", one.file));
    }
    let found = files_under(&case_dir, &target.folder);
    if found.is_empty() {
        return refuse(format!("put what is handed over in {case_rel}/{}/ first", target.folder));
    }
    if let Some((path, _)) = found.iter().find(|(_, link)| *link) {
        return refuse(format!("{case_rel}/{path} is a link; hand over the file itself"));
    }

    let existing = object_in(root, case, &target.file)?;
    // A new revision starts from what the last one said, and not from its package or its day.
    let start = match (&existing, &target.before) {
        (Some(existing), _) => existing.clone(),
        (None, Some(before)) => object_in(root, case, before)?.unwrap_or_default(),
        (None, None) => Map::new(),
    };
    let before = others.iter().find(|one| Some(&one.file) == target.before.as_ref());
    let Some(by) = by.map(Value::from).or_else(|| start.get("by").cloned()) else {
        return refuse("say who hands over, with --by".to_string());
    };
    let all = All(&others);
    let mut upstream: Vec<&Manifest> = others.iter().filter(|one| one.number < target.name.number && all.is_latest(one)).collect();
    upstream.sort_by_key(|one| one.number);

    let old_folder = target.before.as_deref().map(|file| format!("{}/", file.trim_end_matches(".json")));
    let mut paths: Vec<String> = found.into_iter().map(|(path, _)| path).collect();
    let own = [Some(format!("{}/", target.folder)), old_folder.clone()];
    let in_own = |path: &str| own.iter().flatten().any(|folder| path.starts_with(folder.as_str()));
    let listed = start.get("carries").and_then(Value::as_array).into_iter().flatten().filter_map(|one| one["path"].as_str());
    paths.extend(listed.filter(|path| !in_own(path)).map(str::to_string));
    let mut carries = Vec::new();
    for path in paths {
        let fault = desk::not_a_file_of(root, case, &path).or_else(|| is_a_link(&case_dir, &path).then(|| format!("{path} is a link")));
        if let Some(what) = fault {
            return refuse(format!("carries: {path:?}: {what}"));
        }
        match hash::file_sha256(&case_dir.join(&path)) {
            Ok((bytes, sha256)) => carries.push(json!({"path": path, "sha256": sha256, "bytes": bytes})),
            Err(e) => return refuse(format!("{case_rel}/{path} cannot be read ({})", e.kind())),
        }
    }

    let mut claims = start.get("claims").cloned().unwrap_or_else(|| json!([]));
    if let (None, Some(old)) = (&existing, &old_folder) {
        let new = format!("{}/", target.folder);
        for path in claims.as_array_mut().into_iter().flatten().filter_map(|claim| claim["from"].as_array_mut()).flatten() {
            if let Some(rest) = path.as_str().and_then(|path| path.strip_prefix(old.as_str())) {
                *path = json!(format!("{new}{rest}"));
            }
        }
    }

    let mut top = Map::new();
    let mut put = |key: &str, value: Value| top.insert(key.to_string(), value);
    put("format", json!(FORMAT));
    put("case", json!(case));
    put("stage", json!(stage));
    put("rev", json!(target.name.rev));
    put("by", by);
    put("made", existing.as_ref().and_then(|map| map.get("made")).cloned().unwrap_or_else(today));
    if let Some(before) = before {
        put("supersedes_manifest_sha256", json!(before.sha256));
    }
    let name = |one: &&Manifest| json!({"stage": one.stage, "rev": one.rev, "manifest_sha256": one.sha256});
    put("upstream", upstream.iter().map(name).collect());
    put("carries", json!(carries));
    put("claims", claims);
    put("obligations", owed_now(start.get("obligations"), stage, &standing(&upstream)));
    // What else the stage wrote stays, so that the reading below can say what is wrong with it.
    for (key, value) in existing.iter().flatten() {
        if !top.contains_key(key) {
            top.insert(key.clone(), value.clone());
        }
    }

    if existing.as_ref() != Some(&top) && existing.is_some() {
        top.insert("made".to_string(), today());
    }
    let text = serde_json::to_string_pretty(&top).unwrap_or_default() + "\n";
    let sha256 = hash::sha256(text.as_bytes());
    if read(&top, case, &target.file, &target.name, sha256.clone(), &mut problems).is_none() {
        return Err(NotWritten::Faults(problems));
    }
    let file = format!("{case_rel}/{}", target.file);
    if existing.as_ref() == Some(&top) {
        let sha256 = hash::file_sha256(&root.join(&file)).map_or(sha256, |(_, sha256)| sha256);
        return Ok(Written { file, sha256, changed: false });
    }
    match blocks::write(root, &file, &text) {
        Ok(()) => Ok(Written { file, sha256, changed: true }),
        Err(e) => refuse(format!("{file} cannot be written ({e})")),
    }
}

/// The manifest to write, from the case's folder, and the revision before it.
struct Target {
    name: Name,
    file: String,
    folder: String,
    before: Option<String>,
}

/// The latest revision of the stage, or with `new_rev` the next one. A stage that has handed
/// nothing over takes its number from its folder, else the next number free.
fn target(root: &Path, case: &str, stage: &str, new_rev: bool) -> Result<Target, NotWritten> {
    let mut manifests = Vec::new();
    let mut folders = Vec::new();
    for entry in std::fs::read_dir(root.join("cases").join(case).join("handoffs")).into_iter().flatten().filter_map(Result::ok) {
        let Ok(name) = entry.file_name().into_string() else { continue };
        if entry.path().is_dir() {
            folders.extend(name_of(&name));
        } else if let Some(stem) = name.strip_suffix(".json") {
            manifests.extend(name_of(stem).map(|name| (name, format!("handoffs/{stem}"))));
        }
    }
    let latest = manifests.iter().filter(|(name, _)| name.stage == stage).max_by_key(|(name, _)| name.rev);
    Ok(match (latest, new_rev) {
        (None, true) => {
            let why = format!("{stage} has handed nothing over yet, so there is no revision to follow");
            return Err(NotWritten::Refused(1, why));
        }
        (None, false) => {
            let given = folders.iter().find(|name| name.stage == stage && name.rev == 1).map(|name| name.number);
            let used = manifests.iter().map(|(name, _)| name.number).max().unwrap_or(0);
            let name = Name { number: given.unwrap_or(used + 1), stage: stage.to_string(), rev: 1 };
            let folder = format!("handoffs/{}-{stage}", name.number);
            Target { name, file: format!("{folder}.json"), folder, before: None }
        }
        (Some((name, folder)), false) => {
            let before = manifests.iter().find(|(one, _)| one.stage == stage && one.rev + 1 == name.rev);
            let before = before.map(|(_, folder)| format!("{folder}.json"));
            Target { name: name.clone(), file: format!("{folder}.json"), folder: folder.clone(), before }
        }
        (Some((name, before)), true) => {
            let name = Name { rev: name.rev + 1, ..name.clone() };
            let folder = format!("handoffs/{}-{stage}.r{}", name.number, name.rev);
            Target { name, file: format!("{folder}.json"), folder, before: Some(format!("{before}.json")) }
        }
    })
}

/// A manifest as its file has it, before its form is judged; None when there is no such file.
fn object_in(root: &Path, case: &str, file: &str) -> Result<Option<Map<String, Value>>, NotWritten> {
    let rel = format!("cases/{case}/{file}");
    if !root.join(&rel).exists() {
        return Ok(None);
    }
    let mut problems = Vec::new();
    crate::reader::read_object(root, &rel, &mut problems).map(Some).ok_or(NotWritten::Faults(problems))
}

fn today() -> Value {
    json!(clock::utc_text(clock::now())[..10])
}

/// The obligations the stage has written, each with the digest of its text, and after them those
/// left unmet upstream that it does not have yet. The text of one that came from upstream is not
/// the stage's to change, so its digest is left to be judged.
fn owed_now(own: Option<&Value>, stage: &str, upstream: &[(&Manifest, &Obligation)]) -> Value {
    let mut own = own.cloned().unwrap_or_else(|| json!([]));
    let Some(list) = own.as_array_mut() else { return own };
    for map in list.iter_mut().filter_map(Value::as_object_mut) {
        let its_own = map.get("opened_by").and_then(Value::as_str) == Some(stage);
        if let Some(text) = map.get("text").and_then(Value::as_str).filter(|_| its_own || !map.contains_key("text_sha256")) {
            let sha256 = hash::sha256(text.as_bytes());
            map.insert("text_sha256".to_string(), json!(sha256));
        }
    }
    for (_, owed) in upstream.iter().filter(|(_, owed)| owed.state != Owed::Met) {
        if list.iter().any(|one| one["id"].as_str() == Some(&owed.id)) {
            continue;
        }
        let mut one =
            json!({"id": owed.id, "kind": owed.kind, "opened_by": owed.opened_by, "state": "carried", "text_sha256": owed.text_sha256});
        if let Some(text) = &owed.text {
            one["text"] = json!(text);
        }
        list.push(one);
    }
    own
}

#[cfg(test)]
mod tests {
    use super::names;

    #[test]
    fn an_id_is_named_as_a_word_of_its_own() {
        for text in ["OB-3", "[OB-3] open?", "see OB-31 and OB-3.", "OB-3은 열려 있다"] {
            assert!(names(text, "OB-3"), "{text}");
        }
        for text in ["", "OB-31", "XOB-3", "OB-3-b", "a-OB-3"] {
            assert!(!names(text, "OB-3"), "{text}");
        }
    }
}
