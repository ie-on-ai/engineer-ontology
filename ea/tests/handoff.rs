//! `ea handoff`: what one stage of a case hands to the next, how it is written and how it is
//! checked. The case is made up: a survey of a pump, a model of a new seal, a trial of it, a close.

mod common;
use common::{DESK_CASE as PUMP, Scratch, copy_of, ea, edit, problems_of_the_books, put, remove, with_desk};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const OK: &str = "books ok (2 done, 1 in progress)\n";
const CASE: &str = "2026-01-05-pump-seal";
const OVEN: &str = "cases/2026-01-20-oven-ramp";
const HEAT: &str = "Nothing was measured on a hot pump.";
const SPREAD: &str = "The spread between two like seals is not known.";

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn sha_of(s: &Scratch, rel: &str) -> String {
    sha(&std::fs::read(s.root.join(PUMP).join(rel)).unwrap())
}

fn read(s: &Scratch, rel: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(s.root.join(PUMP).join(rel)).unwrap()).unwrap()
}

fn file(s: &Scratch, rel: &str, text: &str) {
    put(&s.root, &format!("{PUMP}/handoffs/{rel}"), text);
}

fn change(s: &Scratch, manifest: &str, f: impl FnOnce(&mut Value)) {
    edit(&s.root, &format!("{PUMP}/handoffs/{manifest}.json"), f);
}

fn write(s: &Scratch, stage: &str, more: &[&str]) {
    let (code, out, err) = ea(&s.root, &[&["handoff", "write", CASE, stage], more].concat());
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
}

/// Four stages handed over, each written twice: first as the command makes it, then with what
/// the stage says of its own work.
fn handed_over() -> Scratch {
    let s = copy_of("books");
    file(&s, "1-survey/days.csv", "day,current\n1,4.1\n");
    write(&s, "survey", &["--by", "agent:survey"]);
    change(&s, "1-survey", |v| {
        v["claims"] = json!([{"id": "C1", "hypothesis": "H1", "kind": "measured", "from": ["handoffs/1-survey/days.csv"]}]);
        v["obligations"] = json!([{"id": "OB-1", "kind": "boundary", "opened_by": "survey", "state": "open", "text": HEAT}]);
    });
    write(&s, "survey", &[]);

    file(&s, "2-model/model.json", "{\"rise\": 0.7}\n");
    file(&s, "2-model/notes.md", "A model of the new seal.\n");
    write(&s, "model", &["--by", "agent:model"]);
    change(&s, "2-model", |v| {
        v["claims"] = json!([{"id": "C2", "hypothesis": "H1", "kind": "predicted", "from": ["handoffs/2-model/model.json"]}]);
        v["obligations"].as_array_mut().unwrap().push(json!(
            {"id": "OB-2", "kind": "evidence", "opened_by": "model", "state": "open", "text": "Measure the rise on a new seal."}));
    });
    write(&s, "model", &[]);

    file(&s, "3-trial/measured.csv", "seal,rise\nnew,0.9\n");
    write(&s, "trial", &["--by", "agent:trial"]);
    change(&s, "3-trial", |v| {
        v["claims"] = json!([{"id": "C3", "hypothesis": "H1", "kind": "measured", "from": ["handoffs/3-trial/measured.csv"]}]);
        v["obligations"][1]["state"] = json!("met");
        v["obligations"][1]["met_by"] = json!("handoffs/3-trial/measured.csv");
        v["obligations"].as_array_mut().unwrap().push(json!(
            {"id": "OB-3", "kind": "qualification", "opened_by": "trial", "state": "open", "text": SPREAD}));
    });
    write(&s, "trial", &[]);

    file(&s, "4-close/summary.md", "The current rises before a leak.\n");
    write(&s, "close", &["--by", "agent:close"]);
    edit(&s.root, &format!("{PUMP}/case.json"), |v| {
        v["open_items"] = json!([{"id": "OB-1", "item": HEAT}, {"item": "What is still owed is OB-3: the spread."}]);
    });
    s
}

/// What `ea handoff check` prints of the case, each line without the folder of the manifests.
fn lines(s: &Scratch) -> Vec<String> {
    let (code, out, err) = ea(&s.root, &["handoff", "check", CASE]);
    assert_eq!((code, err.as_str()), (1, ""), "{out}");
    out.lines().map(|line| line.strip_prefix(&format!("{PUMP}/")).unwrap_or(line).to_string()).collect()
}

// ---- writing ----

#[test]
fn a_manifest_is_written_from_the_folder_beside_it() {
    let s = copy_of("books");
    file(&s, "1-survey/days.csv", "day,current\n1,4.1\n");
    file(&s, "1-survey/more/notes.md", "n\n");
    let (code, out, err) = ea(&s.root, &["handoff", "write", "pump", "survey", "--by", "agent:survey"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let rel = "handoffs/1-survey.json";
    assert_eq!(out, format!("wrote {PUMP}/{rel}\nsha256 {}\n", sha_of(&s, rel)));
    let mut manifest = read(&s, rel);
    let made = manifest.as_object_mut().unwrap().shift_remove("made").unwrap();
    assert_eq!(made.as_str().unwrap().len(), 10);
    assert_eq!(
        manifest,
        json!({
            "format": "ea-handoff-1", "case": CASE, "stage": "survey", "rev": 1, "by": "agent:survey", "upstream": [],
            "carries": [
                {"path": "handoffs/1-survey/days.csv", "sha256": sha(b"day,current\n1,4.1\n"), "bytes": 18},
                {"path": "handoffs/1-survey/more/notes.md", "sha256": sha(b"n\n"), "bytes": 2}
            ],
            "claims": [], "obligations": []
        })
    );
    let keys: Vec<String> = read(&s, rel).as_object().unwrap().keys().cloned().collect();
    assert_eq!(keys, ["format", "case", "stage", "rev", "by", "made", "upstream", "carries", "claims", "obligations"]);
}

#[test]
fn a_later_stage_names_the_earlier_ones_and_takes_over_what_is_owed() {
    let s = handed_over();
    let close = read(&s, "handoffs/4-close.json");
    let upstream: Vec<Value> = [("survey", "1-survey"), ("model", "2-model"), ("trial", "3-trial")]
        .iter()
        .map(|(stage, name)| json!({"stage": stage, "rev": 1, "manifest_sha256": sha_of(&s, &format!("handoffs/{name}.json"))}))
        .collect();
    assert_eq!(close["upstream"], json!(upstream));
    assert_eq!(
        close["obligations"],
        json!([
            {"id": "OB-1", "kind": "boundary", "opened_by": "survey", "state": "carried", "text_sha256": sha(HEAT.as_bytes()), "text": HEAT},
            {"id": "OB-3", "kind": "qualification", "opened_by": "trial", "state": "carried", "text_sha256": sha(SPREAD.as_bytes()), "text": SPREAD}
        ])
    );
    // Written again with nothing new, the file is left as it is.
    let before = sha_of(&s, "handoffs/4-close.json");
    let (code, out, _) = ea(&s.root, &["handoff", "write", CASE, "close"]);
    assert_eq!((code, out), (0, format!("nothing to write\nsha256 {before}\n")));
    assert_eq!(sha_of(&s, "handoffs/4-close.json"), before);
}

#[test]
fn a_file_of_the_case_outside_the_folder_stays_carried() {
    let s = copy_of("books");
    file(&s, "1-survey/days.csv", "a\n");
    write(&s, "survey", &["--by", "x"]);
    change(&s, "1-survey", |v| v["carries"] = json!([{"path": "out/verdict-H1.csv", "sha256": "", "bytes": 0}]));
    write(&s, "survey", &[]);
    let carries = read(&s, "handoffs/1-survey.json")["carries"].clone();
    assert_eq!(carries[0]["path"], "handoffs/1-survey/days.csv");
    assert_eq!((&carries[1]["path"], &carries[1]["sha256"]), (&json!("out/verdict-H1.csv"), &json!(sha_of(&s, "out/verdict-H1.csv"))));
}

#[test]
fn what_cannot_be_written_is_refused_and_nothing_is_written() {
    let s = handed_over();
    let refused = |args: &[&str], code: i32, why: &str| {
        let (found, out, err) = ea(&s.root, &[&["handoff", "write", CASE], args].concat());
        assert_eq!((found, out.as_str()), (code, ""), "{args:?}: {err}");
        assert_eq!(err, format!("ea: nothing is written: {why}\n"), "{args:?}");
    };
    refused(&["paint"], 1, &format!("put what is handed over in {PUMP}/handoffs/5-paint/ first"));
    refused(
        &["model"],
        1,
        &format!("{PUMP}/handoffs/3-trial.json names this manifest; put what changed in {PUMP}/handoffs/2-model.r2/ and add --new-rev"),
    );
    refused(&["model", "--new-rev"], 1, &format!("put what is handed over in {PUMP}/handoffs/2-model.r2/ first"));
    refused(&["paint", "--new-rev"], 1, "paint has handed nothing over yet, so there is no revision to follow");
    refused(&["Paint shop"], 2, "a stage's name is lowercase letters, digits and -, found \"Paint shop\"");
    file(&s, "5-paint/a.md", "a\n");
    refused(&["paint"], 1, "say who hands over, with --by");
    assert!(!s.root.join(PUMP).join("handoffs/5-paint.json").exists());
}

#[test]
fn a_new_revision_starts_from_the_one_before() {
    let s = handed_over();
    file(&s, "2-model.r2/model.json", "{\"rise\": 0.8}\n");
    write(&s, "model", &["--new-rev"]);
    let (first, second) = (read(&s, "handoffs/2-model.json"), read(&s, "handoffs/2-model.r2.json"));
    assert_eq!((&second["rev"], &second["by"]), (&json!(2), &json!("agent:model")));
    assert_eq!(second["supersedes_manifest_sha256"], json!(sha_of(&s, "handoffs/2-model.json")));
    assert_eq!(second["claims"][0]["from"], json!(["handoffs/2-model.r2/model.json"]));
    assert_eq!(second["obligations"], first["obligations"]);
    // What was built on the first revision is now behind, and says so with both digests.
    let (old, new) = (&sha_of(&s, "handoffs/2-model.json")[..12], &sha_of(&s, "handoffs/2-model.r2.json")[..12]);
    let behind =
        |name: &str| format!("handoffs/{name}.json: upstream[1]: names revision 1 of model ({old}), and the latest is revision 2 ({new})");
    assert_eq!(lines(&s), [behind("3-trial"), behind("4-close")]);
}

// ---- checking ----

#[test]
fn four_stages_handed_over_are_ok() {
    let s = handed_over();
    assert_eq!(ea(&s.root, &["handoff", "check"]), (0, "handoffs ok (1 case, 4 manifests)\n".to_string(), String::new()));
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));
    let none = ea(&s.root, &["handoff", "check", "press"]);
    assert_eq!(none, (0, "handoffs ok (no case, no manifest)\n".to_string(), String::new()));
}

#[test]
fn the_form_of_a_manifest_is_checked() {
    type Edit = fn(&mut Value);
    let table: &[(Edit, &str)] = &[
        (|v| v["format"] = json!("ea-handoff-2"), "format: must be one of ea-handoff-1; found \"ea-handoff-2\""),
        (|v| v["note"] = json!("x"), "note: unknown field"),
        (|v| v["case"] = json!("other"), "case: must be 2026-01-05-pump-seal, as the folder, found \"other\""),
        (|v| v["stage"] = json!("test"), "stage: must be close, as the file's name, found \"test\""),
        (|v| v["rev"] = json!(2), "rev: must be 1, as the file's name, found 2"),
        (|v| v["by"] = json!(" "), "by: is blank"),
        (|v| v["made"] = json!("today"), "made: must be a date YYYY-MM-DD, found \"today\""),
        (|v| v["carries"] = json!([]), "carries: is empty, a handoff carries at least one file"),
        (|v| v["carries"][0]["sha256"] = json!("AB"), "carries[0].sha256: must be a SHA-256 of 64 lowercase hex characters, found \"AB\""),
        (
            |v| v["claims"] = json!([{"id": "C", "hypothesis": "H1", "kind": "guessed", "from": ["handoffs/4-close/summary.md"]}]),
            "claims[0].kind: must be one of predicted, measured, decided, demo-fixture; found \"guessed\"",
        ),
        (
            |v| v["claims"] = json!([{"id": "C", "hypothesis": "H1", "kind": "decided", "from": []}]),
            "claims[0].from: is empty, a claim rests on a file",
        ),
        (|v| v["obligations"][0]["met_by"] = json!("x"), "obligations[0].met_by: only an obligation that is met has it"),
        (|v| v["obligations"][0]["state"] = json!("met"), "obligations[0].met_by: missing"),
        (|v| v["obligations"][0]["text"] = json!("Softer."), "obligations[0].text: does not have the digest in text_sha256"),
        (|v| v["obligations"][1]["id"] = json!("OB-1"), "obligations[1].id: \"OB-1\" is there twice"),
        (
            |v| v["pack"] = json!({"image_sha256": format!("sha256-{}", "a".repeat(64)), "state_root": format!("sha256-{}", "a".repeat(64)), "policy_sha256": "a".repeat(64)}),
            "pack.image_sha256: must be a SHA-256 of 64 lowercase hex characters, found \"sha256-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa...",
        ),
        (
            |v| v["pack"] = json!({"image_sha256": "a".repeat(64), "state_root": "b".repeat(64), "policy_sha256": "a".repeat(64)}),
            "pack.state_root: must be sha256- and 64 lowercase hex characters, found \"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb...",
        ),
    ];
    for (edit, line) in table {
        let s = handed_over();
        change(&s, "4-close", edit);
        assert_eq!(lines(&s), [format!("handoffs/4-close.json: {line}")]);
    }
}

#[test]
fn a_manifest_is_named_for_its_place_its_stage_and_its_revision() {
    let s = handed_over();
    file(&s, "close.json", "{}");
    assert_eq!(lines(&s), ["handoffs/close.json: file: must be named N-STAGE.json or N-STAGE.rK.json"]);
    remove(&s.root, &format!("{PUMP}/handoffs/close.json"));
    let text = std::fs::read_to_string(s.root.join(PUMP).join("handoffs/4-close.json")).unwrap();
    file(&s, "3-close.json", &text);
    let found = lines(&s);
    assert!(found.contains(&"handoffs/4-close.json: file: revision 1 of close is in handoffs/3-close.json too".to_string()), "{found:?}");
    remove(&s.root, &format!("{PUMP}/handoffs/4-close.json"));
    let found = lines(&s);
    assert!(found.contains(&"handoffs/3-trial.json: file: 3 is the number of close too".to_string()), "{found:?}");
}

#[test]
fn every_carried_file_has_its_digest() {
    let s = handed_over();
    file(&s, "3-trial/measured.csv", "seal,rise\nnew,0.8\n");
    let (was, is) = (sha(b"seal,rise\nnew,0.9\n"), sha(b"seal,rise\nnew,0.8\n"));
    let changed = format!("handoffs/3-trial/measured.csv has changed: {} in the manifest, {} in the file", &was[..12], &is[..12]);
    assert_eq!(lines(&s), [format!("handoffs/3-trial.json: carries[0].sha256: {changed}")]);
    file(&s, "3-trial/measured.csv", "x\n");
    assert_eq!(lines(&s), ["handoffs/3-trial.json: carries[0].bytes: handoffs/3-trial/measured.csv has 2 bytes, not 18"]);
    remove(&s.root, &format!("{PUMP}/handoffs/3-trial/measured.csv"));
    assert_eq!(lines(&s), ["handoffs/3-trial.json: carries[0].path: no file handoffs/3-trial/measured.csv in the case"]);

    let s = handed_over();
    file(&s, "4-close/late.md", "x\n");
    assert_eq!(lines(&s), ["handoffs/4-close.json: carries: handoffs/4-close/late.md is in the folder and is not carried"]);
    remove(&s.root, &format!("{PUMP}/handoffs/4-close/late.md"));
    change(&s, "4-close", |v| v["carries"][0]["path"] = json!("../2026-01-12-press-drift/case.json"));
    assert!(lines(&s).contains(&"handoffs/4-close.json: carries[0].path: must be a path inside the case".to_string()));
}

#[cfg(unix)]
#[test]
fn a_link_is_not_carried() {
    let s = handed_over();
    let at = s.root.join(PUMP).join("handoffs/4-close");
    std::fs::rename(at.join("summary.md"), s.root.join("elsewhere.md")).unwrap();
    std::os::unix::fs::symlink(s.root.join("elsewhere.md"), at.join("summary.md")).unwrap();
    assert_eq!(lines(&s), ["handoffs/4-close.json: carries[0].path: handoffs/4-close/summary.md is a link; carry the file itself"]);
    let (code, _, err) = ea(&s.root, &["handoff", "write", CASE, "close"]);
    let why = format!("{PUMP}/handoffs/4-close/summary.md is a link; hand over the file itself");
    assert_eq!((code, err), (1, format!("ea: nothing is written: {why}\n")));
}

#[test]
fn an_upstream_manifest_that_changed_is_found() {
    let s = handed_over();
    let was = sha_of(&s, "handoffs/3-trial.json");
    change(&s, "3-trial", |v| v["by"] = json!("someone"));
    let is = sha_of(&s, "handoffs/3-trial.json");
    let line = format!(
        "handoffs/4-close.json: upstream[2]: names revision 1 of trial as {}, and handoffs/3-trial.json is {}",
        &was[..12],
        &is[..12]
    );
    assert_eq!(lines(&s), [line]);
    let s = handed_over();
    change(&s, "4-close", |v| v["upstream"][2]["rev"] = json!(3));
    assert_eq!(lines(&s)[0], "handoffs/4-close.json: upstream[2]: no revision 3 of trial in handoffs/");
    change(&s, "1-survey", |v| v["upstream"] = json!([{"stage": "close", "rev": 1, "manifest_sha256": "a".repeat(64)}]));
    assert!(lines(&s).contains(&"handoffs/1-survey.json: upstream[0]: close does not come before survey".to_string()));
}

#[test]
fn a_revision_names_the_one_before() {
    let s = handed_over();
    file(&s, "4-close.r2/summary.md", "Again.\n");
    write(&s, "close", &["--new-rev"]);
    assert_eq!(ea(&s.root, &["handoff", "check", CASE]).0, 0);
    let before = sha_of(&s, "handoffs/4-close.json");
    change(&s, "4-close.r2", |v| v["supersedes_manifest_sha256"] = json!("a".repeat(64)));
    let line = format!("is aaaaaaaaaaaa, and handoffs/4-close.json is {}", &before[..12]);
    assert_eq!(lines(&s), [format!("handoffs/4-close.r2.json: supersedes_manifest_sha256: {line}")]);
    remove(&s.root, &format!("{PUMP}/handoffs/4-close.json"));
    assert_eq!(lines(&s), ["handoffs/4-close.r2.json: file: no revision 1 of close before it"]);
}

#[test]
fn what_is_owed_is_never_dropped_or_reworded() {
    let s = handed_over();
    change(&s, "4-close", |v| v["obligations"] = json!([v["obligations"][1]]));
    let line = "handoffs/4-close.json: obligations: OB-1 is not met in handoffs/3-trial.json, and is missing here";
    assert_eq!(lines(&s), [line]);

    let s = handed_over();
    change(&s, "4-close", |v| {
        v["obligations"][0]["text"] = json!("Softer.");
        v["obligations"][0]["text_sha256"] = json!(sha(b"Softer."));
    });
    let line = "handoffs/4-close.json: obligations[0].text_sha256: OB-1 has another text than in handoffs/3-trial.json";
    assert_eq!(lines(&s), [line]);

    let s = handed_over();
    change(&s, "4-close", |v| {
        v["obligations"][0]["state"] = json!("met");
        v["obligations"][0]["met_by"] = json!("measured.csv");
    });
    let line = "handoffs/4-close.json: obligations[0].met_by: \"measured.csv\" is not a file this manifest carries";
    assert_eq!(lines(&s), [line]);

    // What an upstream stage met may be left out, as here OB-2, or stay met by the same file.
    let s = handed_over();
    let met = read(&s, "handoffs/3-trial.json")["obligations"][1].clone();
    change(&s, "4-close", |v| v["obligations"].as_array_mut().unwrap().push(met));
    assert_eq!(ea(&s.root, &["handoff", "check", CASE]).0, 0);

    // An obligation that another stage is said to have opened comes from upstream.
    change(&s, "4-close", |v| v["obligations"][1]["id"] = json!("OB-9"));
    assert!(
        lines(&s).contains(&"handoffs/4-close.json: obligations[1].opened_by: trial, and no manifest named upstream has OB-9".to_string())
    );
}

#[test]
fn a_new_revision_keeps_what_the_last_one_opened() {
    let s = handed_over();
    file(&s, "3-trial.r2/measured.csv", "seal,rise\nnew,0.9\n");
    write(&s, "trial", &["--new-rev"]);
    change(&s, "3-trial.r2", |v| {
        v["obligations"].as_array_mut().unwrap().pop();
    });
    let line = "handoffs/3-trial.r2.json: obligations: OB-3 is not met in handoffs/3-trial.json, and is missing here";
    assert!(lines(&s).contains(&line.to_string()), "{:?}", lines(&s));
}

/// The trial was built on the first revision of the model, so that one stays as it was. What it
/// got wrong is mended by the next one, and not held against the case for ever.
#[test]
fn a_new_revision_mends_what_the_last_one_got_wrong() {
    let faults: [fn(&mut Value); 3] = [
        |v| drop(v["obligations"].as_array_mut().unwrap().remove(0)),
        |v| {
            v["obligations"][0]["text"] = json!("Softer.");
            v["obligations"][0]["text_sha256"] = json!(sha(b"Softer."));
        },
        |v| v["claims"][0]["hypothesis"] = json!("H9"),
    ];
    for (i, fault) in faults.into_iter().enumerate() {
        let s = handed_over();
        remove(&s.root, &format!("{PUMP}/handoffs/4-close.json"));
        let right = read(&s, "handoffs/2-model.json");
        change(&s, "2-model", fault);
        assert!(!lines(&s).is_empty());
        file(&s, "2-model.r2/model.json", "{\"rise\": 0.8}\n");
        let (code, _, err) = ea(&s.root, &["handoff", "write", CASE, "model", "--new-rev"]);
        assert_eq!((code, err.as_str()), (0, ""), "fault {i}");
        change(&s, "2-model.r2", |v| {
            v["obligations"] = right["obligations"].clone();
            v["claims"][0]["hypothesis"] = json!("H1");
        });
        write(&s, "trial", &[]);
        assert_eq!(
            ea(&s.root, &["handoff", "check", CASE]),
            (0, "handoffs ok (1 case, 4 manifests)\n".to_string(), String::new()),
            "fault {i}"
        );
    }
}

#[test]
fn a_measured_claim_does_not_rest_on_a_prediction() {
    let claim = |from: &str| json!([{"id": "C4", "hypothesis": "H1", "kind": "measured", "from": [from]}]);
    let fault = |what: &str| format!("handoffs/4-close.json: claims[0].from[0]: {what}");
    for file in ["model.json", "notes.md"] {
        let s = handed_over();
        change(&s, "4-close", |v| v["claims"] = claim(&format!("handoffs/2-model/{file}")));
        let what = format!("a measured claim cannot rest on handoffs/2-model/{file}, which is predicted in handoffs/2-model.json");
        assert_eq!(lines(&s), [fault(&what)]);
    }
    // A copy under another name is the same file.
    let s = handed_over();
    file(&s, "4-close/measured.json", "{\"rise\": 0.7}\n");
    write(&s, "close", &[]);
    change(&s, "4-close", |v| v["claims"] = claim("handoffs/4-close/measured.json"));
    let what = "a measured claim cannot rest on handoffs/4-close/measured.json, which is predicted in handoffs/2-model.json";
    assert_eq!(lines(&s), [fault(what)]);
    // What the trial measured may be claimed as measured, also when a stage that predicts carried it on.
    change(&s, "4-close", |v| v["claims"] = claim("handoffs/3-trial/measured.csv"));
    assert_eq!(ea(&s.root, &["handoff", "check", CASE]).0, 0);
    change(&s, "4-close", |v| v["claims"] = claim("out/verdict-H1.csv"));
    assert_eq!(lines(&s), [fault("\"out/verdict-H1.csv\" is not a file this manifest or an upstream one carries")]);
    change(&s, "4-close", |v| {
        v["claims"] = claim("handoffs/3-trial/measured.csv");
        v["claims"][0]["hypothesis"] = json!("H7");
    });
    assert_eq!(lines(&s), ["handoffs/4-close.json: claims[0].hypothesis: H7 is not a hypothesis of this case"]);
}

#[test]
fn a_made_up_file_is_not_a_measurement_either() {
    let s = copy_of("books");
    file(&s, "1-survey/days.csv", "made up\n");
    write(&s, "survey", &["--by", "x"]);
    change(&s, "1-survey", |v| {
        v["claims"] = json!([{"id": "C1", "hypothesis": "H1", "kind": "demo-fixture", "from": ["handoffs/1-survey/days.csv"]}]);
    });
    file(&s, "2-trial/a.md", "a\n");
    write(&s, "trial", &["--by", "x"]);
    change(&s, "2-trial", |v| {
        v["claims"] = json!([{"id": "C2", "hypothesis": "H1", "kind": "measured", "from": ["handoffs/1-survey/days.csv"]}]);
    });
    let what = "a measured claim cannot rest on handoffs/1-survey/days.csv, which is made up in handoffs/1-survey.json";
    assert_eq!(lines(&s), [format!("handoffs/2-trial.json: claims[0].from[0]: {what}")]);
}

// ---- the close ----

#[test]
fn a_closed_case_has_what_is_owed_in_sight() {
    let s = handed_over();
    edit(&s.root, &format!("{PUMP}/case.json"), |v| v["open_items"] = json!([{"id": "OB-1", "item": HEAT}, {"item": "See OB-31."}]));
    let line = "obligations[1]: the case is done and OB-3 is not met; put it in open_items or in a question of the desk";
    assert_eq!(problems_of_the_books(&s.root), [format!("{PUMP}/handoffs/4-close.json: {line}")]);
    with_desk(&s);
    edit(&s.root, &format!("{PUMP}/desk.json"), |v| v["points"][0]["say"] = json!("Close with [OB-3] open?"));
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));
}

#[test]
fn a_closed_case_ends_in_a_manifest_that_names_every_stage() {
    let s = handed_over();
    change(&s, "4-close", |v| {
        v["upstream"].as_array_mut().unwrap().remove(1);
    });
    let line = "handoffs/4-close.json: upstream: the case is done and its last handoff does not name model (handoffs/2-model.json)";
    assert_eq!(lines(&s), [line]);
}

#[test]
fn a_case_at_work_is_judged_by_the_command_alone() {
    let s = copy_of("books");
    put(&s.root, &format!("{OVEN}/handoffs/1-survey/a.md"), "a\n");
    let (code, _, err) = ea(&s.root, &["handoff", "write", "oven", "survey", "--by", "x"]);
    assert_eq!(code, 0, "{err}");
    // It is not closed, so nothing is asked of a close.
    edit(&s.root, &format!("{OVEN}/handoffs/1-survey.json"), |v| {
        v["obligations"] = json!([{"id": "OB-1", "kind": "k", "opened_by": "survey", "state": "open", "text_sha256": "a".repeat(64)}]);
    });
    assert_eq!(ea(&s.root, &["handoff", "check"]).0, 0);
    put(&s.root, &format!("{OVEN}/handoffs/1-survey/a.md"), "b\n");
    let (code, out, _) = ea(&s.root, &["handoff", "check", "oven"]);
    assert_eq!(code, 1);
    assert!(out.contains("a.md has changed"), "{out}");
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));
}

#[test]
fn the_check_as_data_gives_the_digests_and_where_what_is_owed_stands() {
    let s = handed_over();
    with_desk(&s);
    edit(&s.root, &format!("{PUMP}/desk.json"), |v| v["points"][0]["say"] = json!("Close with [OB-3] open?"));
    let data = |s: &Scratch| -> (i32, Value) {
        let (code, out, _) = ea(&s.root, &["handoff", "check", CASE, "--json"]);
        (code, serde_json::from_str(&out).unwrap())
    };
    let (code, found) = data(&s);
    assert_eq!((code, &found["ok"], &found["problems"]), (0, &json!(true), &json!([])));
    let case = &found["cases"][0];
    assert_eq!((&case["case"], &case["status"]), (&json!(CASE), &json!("done")));
    assert_eq!(
        case["manifests"][1],
        json!({"file": format!("{PUMP}/handoffs/2-model.json"), "stage": "model", "rev": 1, "latest": true, "by": "agent:model",
               "made": case["manifests"][1]["made"], "sha256": sha_of(&s, "handoffs/2-model.json")})
    );
    assert_eq!(case["last"], json!(format!("{PUMP}/handoffs/4-close.json")));
    assert_eq!(
        case["unmet"][0],
        json!({"id": "OB-1", "kind": "boundary", "opened_by": "survey", "text_sha256": sha(HEAT.as_bytes()),
               "open_item": true, "points": []})
    );
    let point = read(&s, "desk.json")["points"][0]["id"].clone();
    assert_eq!(case["unmet"][1]["points"], json!([{"id": point, "decided_by": "agent", "at": null}]));

    put(&s.root, &format!("{PUMP}/decisions.json"), &json!({"version": 1, "decisions": [
        {"at": "2026-12-20T09:30:00Z", "point": point, "choice": "ask", "say": "Close with [OB-3] open?", "title": "Ask", "via": "screen"}]}).to_string());
    assert_eq!(data(&s).1["cases"][0]["unmet"][1]["points"][0], json!({"id": point, "decided_by": "person", "at": "2026-12-20T09:30:00Z"}));

    file(&s, "4-close/summary.md", "x\n");
    let (code, found) = data(&s);
    assert_eq!((code, &found["ok"]), (1, &json!(false)));
    assert_eq!(found["problems"][0]["file"], json!(format!("{PUMP}/handoffs/4-close.json")));
    assert_eq!(found["problems"][0]["field"], json!("carries[0].bytes"));
}

// ---- for a tool that weighs evidence ----

fn export(s: &Scratch) -> Value {
    let (code, out, err) = ea(&s.root, &["handoff", "export", CASE, "--ceg"]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    serde_json::from_str(&out).unwrap()
}

fn relation(v: &Value, to: &str) -> Vec<String> {
    let all = v["relations"].as_array().unwrap().iter().filter(|one| one["to"] == to);
    all.map(|one| one["type"].as_str().unwrap().to_string()).collect()
}

fn bound(v: &Value, concept: &str) -> Vec<Value> {
    v["bindings"].as_array().unwrap().iter().filter(|one| one["concept"] == concept).cloned().collect()
}

#[test]
fn the_case_is_exported_as_claims_caveats_and_the_files_they_rest_on() {
    let s = handed_over();
    let v = export(&s);
    let case = format!("case:{CASE}");
    assert_eq!(
        v["concepts"],
        json!({
            case.as_str(): {"label": "Pump 7: does a seal leak show in the motor current?"},
            "hypothesis:H1": {"label": "H1 (supported): The current rises before a seal change."},
            "hypothesis:H2": {"label": "H2 (cannot tell): The rise gives more notice than the fixed alarm limit."},
            "obligation:OB-1": {"label": format!("OB-1: {HEAT}"),
                "note": format!("boundary, opened by survey, carried in handoffs/4-close.json, text sha256 {}", sha(HEAT.as_bytes()))},
            "obligation:OB-2": {"label": "OB-2: Measure the rise on a new seal.",
                "note": format!("evidence, opened by model, met in handoffs/3-trial.json, text sha256 {}", sha(b"Measure the rise on a new seal."))},
            "obligation:OB-3": {"label": format!("OB-3: {SPREAD}"),
                "note": format!("qualification, opened by trial, carried in handoffs/4-close.json, text sha256 {}", sha(SPREAD.as_bytes()))}
        })
    );
    // Only the files that something rests on, each once.
    assert_eq!(
        v["evidence"],
        json!({
            "file-1": {"source": "handoffs/1-survey/days.csv"},
            "file-2": {"source": "handoffs/2-model/model.json"},
            "file-3": {"source": "handoffs/3-trial/measured.csv"},
            "file-4": {"source": "handoffs/4-close.json"}
        })
    );
    let relations: Vec<Value> = [
        ("supports", "hypothesis:H1"),
        ("qualifies", "hypothesis:H2"),
        ("qualifies", "obligation:OB-1"),
        ("permits", "obligation:OB-2"),
        ("qualifies", "obligation:OB-3"),
    ]
    .iter()
    .map(|(how, to)| json!({"from": case, "type": how, "to": to}))
    .collect();
    assert_eq!(v["relations"], json!(relations));
    let measured = sha(b"seal,rise\nnew,0.9\n");
    let close = sha_of(&s, "handoffs/4-close.json");
    let bindings: Vec<Value> = [
        (
            "hypothesis:H1",
            "file-1",
            "hypothesis:H1:measured",
            format!("C1 in handoffs/1-survey.json, sha256 {}", sha(b"day,current\n1,4.1\n")),
        ),
        (
            "hypothesis:H1",
            "file-2",
            "hypothesis:H1:predicted",
            format!("C2 in handoffs/2-model.json, sha256 {}", sha(b"{\"rise\": 0.7}\n")),
        ),
        ("hypothesis:H1", "file-3", "hypothesis:H1:measured", format!("C3 in handoffs/3-trial.json, sha256 {measured}")),
        ("obligation:OB-1", "file-4", "obligation:OB-1", format!("OB-1 in handoffs/4-close.json, sha256 {close}")),
        ("obligation:OB-2", "file-3", "obligation:OB-2", format!("OB-2 in handoffs/3-trial.json, sha256 {measured}")),
        ("obligation:OB-3", "file-4", "obligation:OB-3", format!("OB-3 in handoffs/4-close.json, sha256 {close}")),
    ]
    .iter()
    .map(|(concept, file, need, from)| json!({"concept": concept, "evidence": file, "requirements": [need], "provenance": from}))
    .collect();
    assert_eq!(v["bindings"], json!(bindings));
    assert_eq!(
        v["requirements"],
        json!(["hypothesis:H1:measured", "hypothesis:H1:predicted", "obligation:OB-1", "obligation:OB-2", "obligation:OB-3"])
    );
    let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["format", "concepts", "evidence", "relations", "bindings", "requirements"]);
    assert_eq!(v["format"], "ceg-source-1");
}

#[test]
fn what_speaks_against_the_case_and_what_is_missing_are_exported_as_such() {
    let s = handed_over();
    edit(&s.root, &format!("{PUMP}/case.json"), |v| v["verdicts"][1]["verdict"] = json!("rejected"));
    change(&s, "4-close", |v| {
        v["obligations"].as_array_mut().unwrap().extend([
            json!({"id": "OB-4", "kind": "opposition", "opened_by": "close", "state": "open", "text": "Two seals\n  showed no rise."}),
            json!({"id": "OB-5", "kind": "evidence", "opened_by": "close", "state": "open", "text_sha256": "a".repeat(64)}),
        ]);
    });
    write(&s, "close", &[]);
    edit(&s.root, &format!("{PUMP}/case.json"), |v| v["open_items"] = json!(["OB-1 OB-3 OB-4 OB-5"]));
    let v = export(&s);
    assert_eq!(relation(&v, "hypothesis:H2"), ["opposes"]);
    assert_eq!(v["concepts"]["hypothesis:H2"]["label"], "H2 (rejected): The rise gives more notice than the fixed alarm limit.");
    assert_eq!(relation(&v, "obligation:OB-4"), ["opposes"]);
    assert_eq!(v["concepts"]["obligation:OB-4"]["label"], "OB-4: Two seals showed no rise.");
    // Evidence that is still owed is a need with nothing to meet it. Its text is not known here.
    assert_eq!(relation(&v, "obligation:OB-5"), ["qualifies"]);
    assert_eq!(v["concepts"]["obligation:OB-5"]["label"], "OB-5: (text not in the manifest)");
    assert!(v["requirements"].as_array().unwrap().contains(&json!("obligation:OB-5")));
    assert_eq!(bound(&v, "obligation:OB-5"), Vec::<Value>::new());
    assert_eq!(bound(&v, "obligation:OB-4").len(), 1);
}

#[test]
fn only_a_closed_case_whose_handoffs_are_in_order_is_exported() {
    let refused = |s: &Scratch, case: &str, why: &str| {
        let found = ea(&s.root, &["handoff", "export", case, "--ceg"]);
        assert_eq!(found, (1, String::new(), format!("ea: nothing is exported: {why}\n")));
    };
    let s = handed_over();
    refused(&s, "oven", &format!("{OVEN} is not done, so its hypotheses have no verdict yet"));
    refused(&s, "press", "cases/2026-01-12-press-drift has no handoffs");
    assert_eq!(ea(&s.root, &["handoff", "export", CASE]).0, 2);

    change(&s, "4-close", |v| v["obligations"][0]["id"] = json!("OB 1"));
    let (code, out, _) = ea(&s.root, &["handoff", "export", CASE, "--ceg"]);
    assert_eq!((code, out.contains("\"format\"")), (1, false));
    assert!(out.contains("OB-1 is not met in handoffs/3-trial.json, and is missing here"), "{out}");

    // The format takes no name with a space in it, and no label over 2000 characters. A caveat
    // is not cut to fit.
    for (id, text, why) in [
        ("OB 9", "Short.".to_string(), "OB 9 has a space in it, and the format takes no such name"),
        ("OB-9", "a".repeat(2000), "what OB-9 says is longer than the 2000 characters the format takes"),
    ] {
        let s = handed_over();
        change(&s, "4-close", |v| {
            v["obligations"]
                .as_array_mut()
                .unwrap()
                .push(json!({"id": id, "kind": "k", "opened_by": "close", "state": "open", "text": text}));
        });
        write(&s, "close", &[]);
        edit(&s.root, &format!("{PUMP}/case.json"), |v| v["open_items"] = json!([format!("OB-1 OB-3 {id}")]));
        refused(&s, CASE, why);
    }
}
