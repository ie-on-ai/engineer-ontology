//! `ea trial`: the agent trial's files under `trial/`, counted against the cases' tags. Each case
//! was planned twice, once with the look-up it saved and once without, and judged blind against a
//! checklist drawn from its review. The numbers below were worked by hand from the fixture `trial`.

mod common;
use common::*;
use serde_json::json;

/// Each line as its words joined by one space.
fn squeezed(out: &str) -> Vec<String> {
    out.lines().map(|line| line.split_whitespace().collect::<Vec<_>>().join(" ")).collect()
}

const PUMP_A: &str = "trial/2026-02-01-pump-a";

/// `ea trial` on a copy that has gone through `change`: its exit code and its output, squeezed.
fn trial_after(change: impl FnOnce(&std::path::Path)) -> (i32, Vec<String>, String) {
    let books = copy_of("trial");
    change(&books.root);
    let (code, out, err) = ea(&books.root, &["trial"]);
    (code, squeezed(&out), err)
}

/// The output of the fixture as it is.
fn base() -> Vec<String> {
    let (code, out, err) = trial_after(|_| {});
    assert_eq!(code, 0, "{out:?}{err}");
    out
}

#[test]
fn trial_counts_every_case_by_hand() {
    let want = [
        "The agent trial: each case in trial/ was planned twice by a fresh agent from what it had at its",
        "start, once with the look-up output it saved and once without, and judged without knowing which",
        "was which. A plan is not run: this measures what a plan foresees, not how the case went.",
        "",
        "1. The checklist: items drawn from the case's review, judged blind",
        "case items with without with the look-up",
        "2026-02-01-pump-a 3 3 1 better",
        "2026-02-02-pump-b 1 0 1 worse",
        "2026-02-03-pump-c 1 1 1 even",
        "better 1, worse 1, even 1, not scored 3: cannot tell (too few decided to show it)",
        "",
        "2. The id form: each plan's ids against the case's tags, field by field",
        "case won lost even left out with the look-up",
        "2026-02-01-pump-a 3 0 2 0 better",
        "2026-02-02-pump-b 0 1 3 1 worse",
        "2026-02-03-pump-c 1 1 2 1 even",
        "2026-02-05-press 1 0 3 1 better",
        "better 2, worse 1, even 1, not scored 2: cannot tell (too few decided to show it)",
        "",
        "Not scored",
        "2026-02-04-compressor checklist: not judged yet; id form: key not opened",
        "2026-02-05-press checklist: no checklist items",
        "2026-02-06-mill every count: key not opened",
        "",
        "Ids on no list",
        "2026-02-03-pump-c with: methods: made-up-method",
    ];
    assert_eq!(base(), want);
}

#[test]
fn no_trial_folder_counts_nothing() {
    let books = copy_of("rehearse");
    let (code, out, err) = ea(&books.root, &["trial"]);
    assert_eq!(code, 0, "{out}{err}");
    let out = squeezed(&out);
    let empty = "better 0, worse 0, even 0, not scored 0: cannot tell (too few decided to show it)";
    assert_eq!(out.iter().filter(|line| *line == empty).count(), 2, "{out:?}");
    assert!(!out.iter().any(|line| line == "Not scored"), "{out:?}");
}

#[test]
fn repeated_ids_count_once() {
    let (code, out, _) = trial_after(|root| {
        edit(root, "trial/2026-02-02-pump-b/X/form.json", |v| v["methods"] = json!(["own-baseline", "own-baseline"]));
    });
    assert_eq!(code, 0);
    assert_eq!(out, base());
}

#[test]
fn stray_files_are_ignored() {
    let (code, out, _) = trial_after(|root| {
        put(root, "trial/.DS_Store", "\u{0}\u{1}");
        put(root, &format!("{PUMP_A}/.DS_Store"), "\u{0}\u{1}");
    });
    assert_eq!(code, 0);
    assert_eq!(out, base());
}

#[test]
fn a_missing_form_unscores_only_the_id_form() {
    let (code, out, err) = trial_after(|root| remove(root, &format!("{PUMP_A}/Y/form.json")));
    assert_eq!(code, 0, "{out:?}{err}");
    for line in [
        "2026-02-01-pump-a 3 3 1 better",
        "2026-02-01-pump-a id form: plan Y not written",
        "better 1, worse 1, even 1, not scored 3: cannot tell (too few decided to show it)",
    ] {
        assert!(out.iter().any(|l| l == line), "missing {line:?} in {out:?}");
    }
}

#[test]
fn a_case_not_closed_is_not_scored() {
    let (code, out, err) = trial_after(|root| {
        put(root, "cases/2026-02-09-fan/case.json", r#"{"status": "context"}"#);
        put(root, "trial/2026-02-09-fan/checklist.json", r#"{"items": [], "dropped": []}"#);
    });
    assert_eq!(code, 0, "{out:?}{err}");
    for line in [
        "2026-02-09-fan every count: not closed yet",
        "better 1, worse 1, even 1, not scored 4: cannot tell (too few decided to show it)",
        "better 2, worse 1, even 1, not scored 3: cannot tell (too few decided to show it)",
    ] {
        assert!(out.iter().any(|l| l == line), "missing {line:?} in {out:?}");
    }
}

/// A refusal: exit 1, no count printed, and the line wanted among the problems. `starts` says
/// whether the line is only the start of a problem.
fn refused(change: impl FnOnce(&std::path::Path), line: &str, starts: bool) {
    let (code, out, err) = trial_after(change);
    assert_eq!(code, 1, "{out:?}{err}");
    assert!(!out.iter().any(|l| l.starts_with("1. The checklist")), "{out:?}");
    let found = out.iter().any(|l| if starts { l.starts_with(line) } else { l == line });
    assert!(found, "missing {line:?} in {out:?}");
}

#[test]
fn a_malformed_file_is_refused() {
    refused(
        |root| edit(root, &format!("{PUMP_A}/X/form.json"), |v| _ = v.as_object_mut().unwrap().remove("faults_from")),
        "trial/2026-02-01-pump-a/X/form.json: faults_from: missing",
        false,
    );
    refused(
        |root| edit(root, "trial/2026-02-03-pump-c/checklist.json", |v| v["dropped"][0]["why"] = json!(" ")),
        "trial/2026-02-03-pump-c/checklist.json: dropped[0].why: is blank",
        false,
    );
    refused(
        |root| edit(root, &format!("{PUMP_A}/checklist.json"), |v| v["items"][0]["from"] = json!({})),
        "trial/2026-02-01-pump-a/checklist.json: items[0].from: must have one field, review or rule",
        false,
    );
    refused(
        |root| edit(root, &format!("{PUMP_A}/checklist.json"), |v| v["items"][0]["from"] = json!({"review": 0})),
        "trial/2026-02-01-pump-a/checklist.json: items[0].from.review:",
        true,
    );
    refused(
        |root| edit(root, &format!("{PUMP_A}/key.json"), |v| v["salt"] = json!("abc")),
        "trial/2026-02-01-pump-a/key.json: salt: must be at least 32 hex characters",
        false,
    );
    refused(
        |root| put(root, "trial/2026-02-02-pump-b/key.sha256", "abc\n"),
        "trial/2026-02-02-pump-b/key.sha256: hash: not a SHA-256: 64 lowercase hex characters",
        false,
    );
    refused(
        |root| edit(root, &format!("{PUMP_A}/judgments.json"), |v| v["X"]["c1"] = json!("yes")),
        "trial/2026-02-01-pump-a/judgments.json: X.c1:",
        true,
    );
}

#[test]
fn a_disagreement_is_refused() {
    refused(
        |root| put(root, "trial/2026-09-09-nothing/checklist.json", r#"{"items": [], "dropped": []}"#),
        "trial/2026-09-09-nothing: folder: names no case under cases/",
        false,
    );
    for line in [
        "trial/2026-02-01-pump-a/checklist.json: items[0].from: names review line 9; the case has 2",
        "trial/2026-02-01-pump-a/checklist.json: from: review line 1 is named by no item and no dropped entry",
    ] {
        refused(|root| edit(root, &format!("{PUMP_A}/checklist.json"), |v| v["items"][0]["from"] = json!({"review": 9})), line, false);
    }
    for line in [
        "trial/2026-02-01-pump-a/checklist.json: items[2].from: names rule some-rule, which the case did not add",
        "trial/2026-02-01-pump-a/checklist.json: from: rule baseline-clean-week is named by no item and no dropped entry",
    ] {
        refused(
            |root| edit(root, &format!("{PUMP_A}/checklist.json"), |v| v["items"][2]["from"] = json!({"rule": "some-rule"})),
            line,
            false,
        );
    }
    refused(
        |root| edit(root, "trial/2026-02-03-pump-c/checklist.json", |v| v["dropped"] = json!([])),
        "trial/2026-02-03-pump-c/checklist.json: from: review line 2 is named by no item and no dropped entry",
        false,
    );
    refused(
        |root| edit(root, &format!("{PUMP_A}/checklist.json"), |v| v["items"][1]["id"] = json!("c1")),
        "trial/2026-02-01-pump-a/checklist.json: items[1].id: c1 is used twice",
        false,
    );
    refused(
        |root| edit(root, &format!("{PUMP_A}/judgments.json"), |v| _ = v["X"].as_object_mut().unwrap().remove("c3")),
        "trial/2026-02-01-pump-a/judgments.json: X: misses item c3",
        false,
    );
    refused(
        |root| edit(root, &format!("{PUMP_A}/judgments.json"), |v| v["Y"]["c9"] = json!(true)),
        "trial/2026-02-01-pump-a/judgments.json: Y.c9: names no item on the checklist",
        false,
    );
    refused(
        |root| remove(root, "trial/2026-02-02-pump-b/checklist.json"),
        "trial/2026-02-02-pump-b/judgments.json: checklist: there is no checklist.json to judge against",
        false,
    );
    refused(
        |root| remove(root, &format!("{PUMP_A}/key.sha256")),
        "trial/2026-02-01-pump-a/key.json: key.sha256: missing; the key's hash is committed before the key",
        false,
    );
    refused(
        |root| edit(root, &format!("{PUMP_A}/key.json"), |v| v["look_up"] = json!("Y")),
        "trial/2026-02-01-pump-a/key.sha256: hash: does not match key.json",
        false,
    );
    refused(
        |root| remove(root, "cases/2026-02-01-pump-a/tags.json"),
        "trial/2026-02-01-pump-a: tags: the case has no tags to score against",
        false,
    );
}

#[test]
fn a_hash_without_a_newline_is_accepted() {
    let (code, out, err) = trial_after(|root| {
        let rel = format!("{PUMP_A}/key.sha256");
        let first: String = std::fs::read_to_string(root.join(&rel)).unwrap().chars().take(64).collect();
        put(root, &rel, &first);
    });
    assert_eq!(code, 0, "{out:?}{err}");
    assert_eq!(out, base());
}

#[test]
fn the_base_fixture_has_no_disagreement() {
    let (code, out, err) = trial_after(|_| {});
    assert_eq!(code, 0, "{out:?}{err}");
}

#[test]
fn check_ignores_trial() {
    let books = copy_of("books");
    put(&books.root, "trial/x/checklist.json", "not json");
    let (code, out, err) = ea(&books.root, &["check"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out, "books ok (2 done, 1 in progress)\n");
}

#[test]
fn help_names_trial() {
    let books = copy_of("books");
    let (code, out, err) = ea(&books.root, &["--help"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(squeezed(&out).iter().any(|line| line.starts_with("trial Count the agent trial")), "{out}");
}

#[test]
fn a_plan_that_says_none_wins_where_the_case_has_none() {
    // The lists hold an id `none`, and a case's tags write "nothing held back" with it. A plan
    // may say the same with an empty list: both spellings are the same answer.
    for said in [json!([]), json!(["none"])] {
        let (code, out, err) = trial_after(|root| {
            edit(root, "cases/2026-02-02-pump-b/tags.json", |v| v["hold_back"] = json!(["none"]));
            edit(root, "trial/2026-02-02-pump-b/Y/form.json", |v| v["hold_back"] = said.clone());
        });
        assert_eq!(code, 0, "{out:?}{err}");
        assert!(out.iter().any(|l| l == "2026-02-02-pump-b 1 1 2 1 even"), "with {said}: {out:?}");
    }
}

#[test]
fn a_reused_salt_is_refused() {
    let copied = |to: &'static str, files: &'static [&'static str]| {
        move |root: &std::path::Path| {
            for file in files {
                let text = std::fs::read_to_string(root.join(format!("{PUMP_A}/{file}"))).unwrap();
                put(root, &format!("trial/{to}/{file}"), &text);
            }
        }
    };
    refused(
        copied("2026-02-03-pump-c", &["key.json", "key.sha256"]),
        "trial/2026-02-03-pump-c/key.sha256: hash: the same as trial/2026-02-01-pump-a/key.sha256; each key needs a salt of its own",
        false,
    );
    refused(
        copied("2026-02-06-mill", &["key.sha256"]),
        "trial/2026-02-06-mill/key.sha256: hash: the same as trial/2026-02-01-pump-a/key.sha256; each key needs a salt of its own",
        false,
    );
}

#[test]
fn a_step_taken_out_of_order_is_refused() {
    refused(
        |root| {
            let key = "{\n  \"look_up\": \"Y\",\n  \"salt\": \"0123456789abcdef0123456789abcd04\"\n}\n";
            put(root, "trial/2026-02-04-compressor/key.json", key);
        },
        "trial/2026-02-04-compressor/key.json: judgments.json: missing; the key is opened only after the judgments are committed",
        false,
    );
    refused(
        |root| remove(root, "trial/2026-02-02-pump-b/checklist.json"),
        "trial/2026-02-02-pump-b: checklist.json: missing; the checklist is committed before any plan",
        false,
    );
}
