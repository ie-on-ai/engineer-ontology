//! Generated text: the case table, the counts block and the index come from the done cases; the
//! method table and the questions about a dataset's shape come from the name lists and the tags.
//! `ea write` fills marked blocks and touches no other byte; a broken marker writes nothing.

mod common;
use common::*;
use std::fs::read_to_string;

const PUMP: &str = "cases/2026-01-05-pump-seal";
const PRESS: &str = "cases/2026-01-12-press-drift";
const DOC: &str = "docs/summary.md";
const MAP: &str = "docs/method-map.md";
const INDEX: &str = "cases/index.json";

const TABLE: &str = "\
| Case | Question | Data | Hypotheses | Supported | Rejected | Cannot tell |
|---|---|---|---|---|---|---|
| Pump seal | 2. Is it running right? | one pump, 30 days | 2 | 1 | 0 | 1 |
| Press drift | 3. Same as its peers? 5. Keep it running | one press, 2 years \\| 3 shifts | 3 | 1 | 2 | 0 |
| **Total** | | | **5** | **2** | **2** | **1** |
";

const COUNTS: &str = "\
- Cases closed: 2.
- By question: 1: 0, 2: 1, 3: 0, 4: 0, 5: 1.
- Hypotheses: 5 (2 supported, 2 rejected, 1 cannot tell).
- Findings: 3.
- Dataset records read: 3.
";

const METHODS: &str = "\
| If the data has… | the method is… | it answers question | used here |
|---|---|---|---|
| there is a period known to be normal, or states that are set | the machine against its own baseline | 2, 5 | Pump seal (against the first week) |
| the level moves slowly | change points in a level | 5 | Press drift |
| **several machines do the same work** | **the machine against its peers** | 3 | not yet |
";

const SHAPE: &str = "\
1. **How many machines are there?** `one-unit` one machine; `several-units` several machines.
2. **What is known about the machine's state?** `normal-period` a period known to be normal; `set-states` states set by the operator.
3. **How fast does the damage grow?** `slow` slowly, over weeks or more.
";

const NO_LISTS: &str = "ea: this repository has no lists/, so there is nothing to sort by\n";

const EXPECT: &str = "<!-- ea:expect hypotheses=5 cannot_tell=1 -->\n";

/// Runs `ea check`, expects exit code 1, and returns the lines printed.
fn problems(s: &Scratch) -> Vec<String> {
    let (code, out, _) = ea(&s.root, &["check"]);
    assert_eq!(code, 1, "{out}");
    out.lines().map(String::from).collect()
}

fn ok(s: &Scratch) {
    assert_eq!(ea(&s.root, &["check"]), (0, "books ok (2 done, 1 in progress)\n".to_string(), String::new()));
}

fn doc(s: &Scratch) -> String {
    read_to_string(s.root.join(DOC)).unwrap()
}

fn map(s: &Scratch) -> String {
    read_to_string(s.root.join(MAP)).unwrap()
}

/// Replaces one piece of the document. The piece must be there.
fn change_doc(s: &Scratch, from: &str, to: &str) {
    let text = doc(s);
    assert!(text.contains(from), "{from:?}");
    put(&s.root, DOC, &text.replacen(from, to, 1));
}

#[test]
fn the_cases_table() {
    let s = copy_of("books");
    assert_eq!(ea(&s.root, &["table", "cases"]), (0, TABLE.to_string(), String::new()));
}

#[test]
fn the_counts_block() {
    let s = copy_of("books");
    assert_eq!(ea(&s.root, &["table", "counts"]), (0, COUNTS.to_string(), String::new()));
}

#[test]
fn the_method_table_prints() {
    let s = copy_of("books");
    assert_eq!(ea(&s.root, &["table", "methods"]), (0, METHODS.to_string(), String::new()));
}

#[test]
fn the_shape_questions_print() {
    let s = copy_of("books");
    assert_eq!(ea(&s.root, &["table", "shape"]), (0, SHAPE.to_string(), String::new()));
}

#[test]
fn the_fixture_method_map_holds_both_blocks() {
    let s = copy_of("books");
    let text = map(&s);
    assert!(text.contains(&format!("<!-- ea:begin shape -->\n{SHAPE}<!-- ea:end shape -->\n")), "{text}");
    assert!(text.contains(&format!("<!-- ea:begin methods -->\n{METHODS}<!-- ea:end methods -->\n")), "{text}");
    assert!(text.ends_with("A remark written by hand, which no write may touch.\n"), "{text}");
    ok(&s);
}

#[test]
fn a_methods_block_is_kept_fresh() {
    let s = copy_of("books");
    let before = map(&s);
    edit(&s.root, &format!("{PUMP}/tags.json"), |v| v["method_notes"]["own-baseline"] = "day | night".into());
    assert_eq!(problems(&s), [format!("{MAP}: ea:begin methods: stale, run bin/ea write")]);
    assert_eq!(ea(&s.root, &["write", "--check"]), (1, format!("would change: {MAP}\n"), String::new()));
    assert_eq!(ea(&s.root, &["write"]), (0, format!("wrote {MAP}\n"), String::new()));
    // Only the one cell moved, and its bar is written so that the row still has four cells.
    assert_eq!(map(&s), before.replace("Pump seal (against the first week) |", "Pump seal (day \\| night) |"));
    assert_eq!(ea(&s.root, &["write"]), (0, "nothing to write\n".to_string(), String::new()));
    ok(&s);
}

#[test]
fn a_shape_block_is_kept_fresh() {
    let s = copy_of("books");
    edit(&s.root, "lists/data-shape.json", |v| {
        v[2]["ticks"].as_array_mut().unwrap().push(serde_json::json!({"id": "fast", "title": "within\n  hours"}));
    });
    assert_eq!(problems(&s), [format!("{MAP}: ea:begin shape: stale, run bin/ea write")]);
    assert_eq!(ea(&s.root, &["write"]), (0, format!("wrote {MAP}\n"), String::new()));
    assert!(map(&s).contains("3. **How fast does the damage grow?** `slow` slowly, over weeks or more; `fast` within hours.\n"));
    ok(&s);
}

#[test]
fn a_method_with_several_cases_names_each() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PRESS}/tags.json"), |v| v["methods"] = serde_json::json!(["change-points", "own-baseline"]));
    let (code, out, _) = ea(&s.root, &["table", "methods"]);
    assert_eq!(code, 0);
    assert_eq!(
        out.lines().nth(2).unwrap(),
        "| there is a period known to be normal, or states that are set | the machine against its own baseline | 2, 5 | Pump seal (against the first week); Press drift |"
    );
}

#[test]
fn a_case_whose_short_name_is_blank_goes_by_its_id_in_the_method_table() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PRESS}/tags.json"), |v| v["short"] = " ".into());
    let (code, out, _) = ea(&s.root, &["table", "methods"]);
    assert_eq!(code, 0);
    assert_eq!(out.lines().nth(3).unwrap(), "| the level moves slowly | change points in a level | 5 | 2026-01-12-press-drift |");
}

#[test]
fn a_line_break_in_a_method_does_not_break_its_row() {
    let s = copy_of("books");
    edit(&s.root, "lists/methods.json", |v| {
        v[2]["when"] = "several machines\n  do the same work ".into();
        v[2]["title"] = " the machine against\nits peers".into();
    });
    assert_eq!(ea(&s.root, &["table", "methods"]), (0, METHODS.to_string(), String::new()));
}

#[test]
fn a_table_that_needs_lists_says_so_without_them() {
    let s = copy_of("books");
    remove(&s.root, "lists");
    for table in ["methods", "shape"] {
        assert_eq!(ea(&s.root, &["table", table]), (1, String::new(), NO_LISTS.to_string()));
    }
    // The tables that need no list still print.
    assert_eq!(ea(&s.root, &["table", "cases"]), (0, TABLE.to_string(), String::new()));
}

/// The lists are private to this repository. A copy of a document elsewhere keeps the text it
/// was given: without lists a block that needs them is neither written nor called stale.
#[test]
fn blocks_that_need_lists_are_left_alone_without_them() {
    let s = copy_of("books");
    remove(&s.root, "lists");
    let given = map(&s).replace(METHODS, "a copy that was given this text\n").replace(SHAPE, "");
    assert!(!given.contains("| If the data has"));
    put(&s.root, MAP, &given);
    assert_eq!(ea(&s.root, &["write", "--check"]), (0, "generated text is up to date\n".to_string(), String::new()));
    ok(&s);

    // The blocks that need no list are still written, and the method map is not touched.
    remove(&s.root, &format!("{PUMP}/tags.json"));
    remove(&s.root, &format!("{PRESS}/tags.json"));
    assert_eq!(ea(&s.root, &["write", "--check"]), (1, format!("would change: {DOC}\n"), String::new()));
    assert_eq!(ea(&s.root, &["write"]), (0, format!("wrote {DOC}\n"), String::new()));
    assert_eq!(map(&s), given);
    ok(&s);
}

#[test]
fn a_fresh_fixture_is_up_to_date() {
    let s = copy_of("books");
    assert_eq!(ea(&s.root, &["write", "--check"]), (0, "generated text is up to date\n".to_string(), String::new()));
}

#[test]
fn write_fills_the_blocks_and_the_index_and_nothing_else() {
    let s = copy_of("books");
    let before = doc(&s);
    let index = read_to_string(s.root.join(INDEX)).unwrap();
    // Empty the cases block and delete the index.
    let emptied = before.replace(TABLE, "");
    assert_ne!(emptied, before);
    put(&s.root, DOC, &emptied);
    remove(&s.root, INDEX);
    assert_eq!(ea(&s.root, &["write", "--check"]), (1, format!("would change: {INDEX}\nwould change: {DOC}\n"), String::new()));
    assert_eq!(ea(&s.root, &["write"]), (0, format!("wrote {INDEX}\nwrote {DOC}\n"), String::new()));
    assert_eq!(doc(&s), before); // the fenced example too
    assert_eq!(read_to_string(s.root.join(INDEX)).unwrap(), index);
    assert_eq!(ea(&s.root, &["write"]), (0, "nothing to write\n".to_string(), String::new()));
}

#[test]
fn the_fixture_document_holds_both_blocks_and_its_example() {
    let s = copy_of("books");
    let text = doc(&s);
    assert!(text.contains(&format!("<!-- ea:begin counts -->\n{COUNTS}<!-- ea:end counts -->\n")), "{text}");
    assert!(text.contains(&format!("<!-- ea:begin cases -->\n{TABLE}<!-- ea:end cases -->\n")), "{text}");
    assert!(text.ends_with("```\n<!-- ea:begin cases -->\nthis line is an example and must stay as it is\n<!-- ea:end cases -->\n```\n"));
}

#[test]
fn write_leaves_no_other_file_behind() {
    let s = copy_of("books");
    remove(&s.root, INDEX);
    change_doc(&s, TABLE, "");
    let names = |dir: &str| {
        let mut names: Vec<String> =
            std::fs::read_dir(s.root.join(dir)).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    };
    let docs = names("docs");
    let mut cases = names("cases");
    assert_eq!(ea(&s.root, &["write"]).0, 0);
    cases.push("index.json".to_string());
    cases.sort();
    assert_eq!((names("docs"), names("cases")), (docs, cases));
}

#[test]
fn the_index_holds_every_done_case_in_id_order_as_typed() {
    let s = copy_of("books");
    let text = read_to_string(s.root.join(INDEX)).unwrap();
    assert!(text.ends_with("}\n"));
    assert!(text.starts_with("{\n  \"cases\": [\n    {\n      \"id\": \"2026-01-05-pump-seal\",\n"), "{text}");
    assert!(text.contains("drift at 40 °C – \\\"slow\\\" strokes"));
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let ids: Vec<&str> = v["cases"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["2026-01-05-pump-seal", "2026-01-12-press-drift"]); // the unfinished oven case is not there
    let keys: Vec<&str> = v["cases"][0].as_object().unwrap().keys().map(|k| k.as_str()).collect();
    assert_eq!(keys, ["id", "title", "question", "dataset", "status", "findings"]);
    assert_eq!(v["cases"][0]["status"], "done");
    let fkeys: Vec<&str> = v["cases"][0]["findings"][0].as_object().unwrap().keys().map(|k| k.as_str()).collect();
    assert_eq!(fkeys, ["id", "statement"]);
}

#[test]
fn an_unfinished_case_a_new_record_a_new_rule_and_a_new_test_move_no_generated_text() {
    let s = copy_of("books");
    edit(&s.root, "cases/2026-01-20-oven-ramp/case.json", |v| {
        v["status"] = "testing".into();
        v["title"] = "Oven 2: the ramp".into();
        v["findings"] = serde_json::json!([{"id": "F1", "statement": "made up"}]);
    });
    put(&s.root, "datasets/extra.json", "{\"name\": \"extra\"}\n");
    put(&s.root, "rules/r.md", "## use-brackets: made up\n\n**Last used:** not yet used here\n");
    put(&s.root, "tests/test-three.R", "stopifnot(TRUE)\n");
    assert_eq!(ea(&s.root, &["write", "--check"]), (0, "generated text is up to date\n".to_string(), String::new()));
    ok(&s);
}

#[test]
fn a_done_case_without_tags_is_shown_by_its_id_and_write_goes_on() {
    let s = copy_of("books");
    remove(&s.root, &format!("{PUMP}/tags.json"));
    let (code, out, _) = ea(&s.root, &["table", "cases"]);
    assert_eq!(code, 0);
    assert_eq!(out.lines().nth(2).unwrap(), "| 2026-01-05-pump-seal | 2. Is it running right? | | 2 | 1 | 0 | 1 |");
    // The method table loses the case too: a case without tags is no use of a method.
    assert_eq!(ea(&s.root, &["write"]), (0, format!("wrote {MAP}\nwrote {DOC}\n"), String::new()));
    assert!(map(&s).contains(
        "| **there is a period known to be normal, or states that are set** | **the machine against its own baseline** | 2, 5 | not yet |\n"
    ));
    // The books still disagree, and check says so; the generated text is fresh now, and the pin holds.
    assert_eq!(
        ea(&s.root, &["check"]),
        (1, format!("{PUMP}/tags.json: file: missing, a done case needs tags once lists/ exists\n"), String::new())
    );
}

#[test]
fn empty_tags_show_the_case_by_its_id() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/tags.json"), |v| {
        v["short"] = " ".into();
        v["data"] = "".into();
    });
    let (code, out, _) = ea(&s.root, &["table", "cases"]);
    assert_eq!(code, 0);
    assert_eq!(out.lines().nth(2).unwrap(), "| 2026-01-05-pump-seal | 2. Is it running right? | | 2 | 1 | 0 | 1 |");
}

#[test]
fn a_line_break_in_a_cell_does_not_break_the_row() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/tags.json"), |v| v["data"] = "one pump,\n30 days".into());
    let (code, out, _) = ea(&s.root, &["table", "cases"]);
    assert_eq!(code, 0);
    assert_eq!(out, TABLE);
}

#[test]
fn a_table_stops_when_a_file_does_not_read() {
    let s = copy_of("books");
    put(&s.root, &format!("{PRESS}/case.json"), "{ \"id\":");
    for table in ["cases", "counts", "methods", "shape"] {
        let (code, out, err) = ea(&s.root, &["table", table]);
        assert_eq!((code, err.as_str()), (1, ""), "{out}");
        assert_eq!(out.lines().count(), 1, "{out}");
        assert!(out.starts_with(&format!("{PRESS}/case.json: file: not valid JSON")), "{out}");
    }
}

#[test]
fn an_unknown_table_is_a_wrong_command_line() {
    let s = copy_of("books");
    let (code, out, _) = ea(&s.root, &["table", "nothing"]);
    assert_eq!((code, out.as_str()), (2, ""));
}

#[test]
fn an_unclosed_block_is_a_problem_and_nothing_is_written() {
    let s = copy_of("books");
    change_doc(&s, "<!-- ea:end cases -->\n", ""); // the first one, which is not inside the fence
    remove(&s.root, INDEX);
    let before = doc(&s);
    let line = format!("{DOC}: line 13: ea:begin cases is never closed\n");
    assert_eq!(ea(&s.root, &["write"]), (1, line.clone(), String::new()));
    assert_eq!(ea(&s.root, &["write", "--check"]), (1, line, String::new()));
    assert_eq!(doc(&s), before);
    assert!(!s.root.join(INDEX).exists());
}

#[test]
fn an_unknown_block_is_a_problem() {
    let s = copy_of("books");
    put(&s.root, DOC, &format!("{}\n<!-- ea:begin totals -->\n<!-- ea:end totals -->\n", doc(&s)));
    assert_eq!(problems(&s), [format!("{DOC}: ea:begin totals: unknown block, the known ones are cases, counts, methods and shape")]);
}

#[test]
fn an_end_without_its_begin_is_a_problem() {
    let s = copy_of("books");
    let text = doc(&s);
    let number = text.lines().count() + 2;
    put(&s.root, DOC, &format!("{text}\n<!-- ea:end counts -->\n"));
    assert_eq!(problems(&s), [format!("{DOC}: line {number}: ea:end counts has no open ea:begin")]);
}

#[test]
fn a_block_opened_inside_another_is_nested() {
    let s = copy_of("books");
    change_doc(&s, "<!-- ea:begin cases -->\n", "<!-- ea:begin counts -->\n<!-- ea:begin cases -->\n");
    assert_eq!(problems(&s), [format!("{DOC}: line 14: ea:begin cases is nested inside the open block counts")]);
}

#[test]
fn a_line_that_is_nearly_a_marker_is_a_problem() {
    let nearly = [
        "<!-- ea:expects hypotheses=5 -->",
        "<!-- ea:expect hypotheses=5",
        "<!--ea:begin cases-->",
        "<!-- ea:begin -->",
        "<!-- ea:end cases counts -->",
        "<!-- ea:expect -->",
    ];
    for line in nearly {
        let s = copy_of("books");
        let text = doc(&s);
        let number = text.lines().count() + 2;
        put(&s.root, DOC, &format!("{text}\n{line}\n"));
        let what = "a comment that begins ea: must read <!-- ea:begin NAME -->, <!-- ea:end NAME --> or <!-- ea:expect name=number -->";
        assert_eq!(problems(&s), [format!("{DOC}: line {number}: {what}")], "{line}");
        assert_eq!(ea(&s.root, &["write"]).0, 1, "{line}");
    }
}

#[test]
fn an_expect_line_that_no_longer_holds() {
    let s = copy_of("books");
    change_doc(&s, EXPECT, "<!-- ea:expect hypotheses=4 cannot_tell=1 -->\n");
    assert_eq!(problems(&s), [format!("{DOC}: line 23: ea:expect hypotheses: the text was written for 4, the count is now 5")]);
}

#[test]
fn each_pin_that_fails_is_named_by_its_line() {
    let s = copy_of("books");
    change_doc(&s, EXPECT, "<!-- ea:expect hypotheses=4 cannot_tell=1 -->\n");
    put(&s.root, DOC, &format!("{}\nFour, it says again.\n\n<!-- ea:expect hypotheses=4 -->\n", doc(&s)));
    assert_eq!(
        problems(&s),
        [
            format!("{DOC}: line 23: ea:expect hypotheses: the text was written for 4, the count is now 5"),
            format!("{DOC}: line 35: ea:expect hypotheses: the text was written for 4, the count is now 5"),
        ]
    );
}

#[test]
fn a_pin_inside_a_block_is_not_checked() {
    let s = copy_of("books");
    change_doc(&s, "- Findings: 3.\n", "- Findings: 3.\n<!-- ea:expect hypotheses=99 -->\n");
    let (_, out, _) = ea(&s.root, &["check"]);
    assert!(!out.contains("ea:expect"), "{out}");
    assert!(!out.contains("99"), "{out}");
}

#[test]
fn two_blocks_of_one_known_name_are_both_filled() {
    let s = copy_of("books");
    put(
        &s.root,
        "docs/twice.md",
        "<!-- ea:begin counts -->\nold\n<!-- ea:end counts -->\nmid\n<!-- ea:begin counts -->\n<!-- ea:end counts -->\n",
    );
    assert_eq!(ea(&s.root, &["write"]), (0, "wrote docs/twice.md\n".to_string(), String::new()));
    let text = read_to_string(s.root.join("docs/twice.md")).unwrap();
    assert_eq!(
        text,
        format!(
            "<!-- ea:begin counts -->\n{COUNTS}<!-- ea:end counts -->\nmid\n<!-- ea:begin counts -->\n{COUNTS}<!-- ea:end counts -->\n"
        )
    );
}

#[test]
fn an_expect_line_with_an_unknown_count() {
    let s = copy_of("books");
    change_doc(&s, EXPECT, "<!-- ea:expect hypothesis=5 -->\n");
    assert_eq!(problems(&s), [format!("{DOC}: line 23: ea:expect hypothesis: no such count")]);
}

#[test]
fn an_expect_item_is_a_name_and_a_whole_number() {
    let s = copy_of("books");
    change_doc(&s, EXPECT, "<!-- ea:expect hypotheses=five cannot_tell =2 findings=3 -->\n");
    assert_eq!(
        problems(&s),
        [
            format!("{DOC}: line 23: ea:expect hypotheses: \"five\" is not a whole number"),
            format!("{DOC}: line 23: ea:expect: \"=2\" is not written as name=number"),
            format!("{DOC}: line 23: ea:expect: \"cannot_tell\" is not written as name=number"),
        ]
    );
}

#[test]
fn an_expect_line_inside_fenced_code_is_an_example() {
    let s = copy_of("books");
    put(&s.root, DOC, &format!("{}\n~~~\n<!-- ea:expect hypotheses=99 -->\n<!-- ea:begin nothing -->\n~~~\n", doc(&s)));
    ok(&s);
}

/// Puts a document that quotes a block as an example into the books. The check must pass, and
/// `ea write` must leave the document as it is.
fn stays_as_it_is(quoted: &str) {
    let s = copy_of("books");
    let text = format!("# How a block is marked\n\n{quoted}\nafter\n");
    put(&s.root, "docs/extra.md", &text);
    ok(&s);
    assert_eq!(ea(&s.root, &["write"]), (0, "nothing to write\n".to_string(), String::new()));
    assert_eq!(read_to_string(s.root.join("docs/extra.md")).unwrap(), text);
}

const EXAMPLE: &str = "<!-- ea:begin cases -->\nan example row that must stay\n<!-- ea:end cases -->\n";

#[test]
fn an_example_in_a_longer_fence_that_shows_a_fence_stays_as_it_is() {
    stays_as_it_is(&format!("````markdown\n```\n{EXAMPLE}```\n````\n"));
}

#[test]
fn an_example_after_a_fence_line_that_goes_on_stays_as_it_is() {
    stays_as_it_is(&format!("````\n```not-a-close\n{EXAMPLE}````\n"));
}

#[test]
fn an_example_in_an_indented_code_block_stays_as_it_is() {
    stays_as_it_is(&EXAMPLE.lines().map(|line| format!("    {line}\n")).collect::<String>());
}

#[test]
fn an_ea_comment_that_does_not_begin_its_line_is_not_a_marker() {
    let s = copy_of("books");
    put(&s.root, DOC, &format!("{}\n- a list item\n  <!-- ea:expect hypotheses=99 -->\n", doc(&s)));
    ok(&s);
}

#[test]
fn a_number_that_has_moved_does_not_stop_the_write() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/case.json"), |v| {
        v["hypotheses"].as_array_mut().unwrap().push(serde_json::json!({"id": "H3", "statement": "made up", "status": "tested"}));
        v["verdicts"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"hypothesis": "H3", "verdict": "rejected", "deciding_number": 1, "test": "T2"}));
    });
    put(&s.root, &format!("{PUMP}/out/verdict-H3.csv"), "hypothesis,verdict,deciding_number,deciding_text\nH3,rejected,1,made up\n");
    edit(&s.root, &format!("{PUMP}/tags.json"), |v| v["hypotheses"]["H3"] = "beats".into());
    // The blocks are filled although the sentence is now behind; check then names the sentence.
    assert_eq!(ea(&s.root, &["write"]), (0, format!("wrote {DOC}\n"), String::new()));
    assert!(doc(&s).contains("- Hypotheses: 6 (2 supported, 3 rejected, 1 cannot tell).\n"));
    assert_eq!(problems(&s), [format!("{DOC}: line 23: ea:expect hypotheses: the text was written for 5, the count is now 6")]);
}

#[test]
fn check_reports_stale_generated_text() {
    let s = copy_of("books");
    edit(&s.root, &format!("{PUMP}/case.json"), |v| {
        v["findings"].as_array_mut().unwrap().push(serde_json::json!({"id": "F3", "statement": "made up"}));
    });
    assert_eq!(
        problems(&s),
        [format!("{INDEX}: file: stale, run bin/ea write"), format!("{DOC}: ea:begin counts: stale, run bin/ea write")]
    );
    assert_eq!(ea(&s.root, &["write"]).0, 0);
    ok(&s);
}

#[test]
fn generated_text_is_judged_while_the_books_disagree() {
    let s = copy_of("books");
    remove(&s.root, INDEX);
    edit(&s.root, &format!("{PUMP}/tags.json"), |v| v["machine"] = "lathe".into());
    assert_eq!(
        problems(&s),
        [format!("{PUMP}/tags.json: machine: \"lathe\" is not on lists/equipment.json"), format!("{INDEX}: file: stale, run bin/ea write"),]
    );
}

/// Another case is in the middle of its close: it is done but has no tags yet. Whoever runs the
/// check must still be told that their own sentence is behind.
#[test]
fn a_pin_is_judged_beside_a_done_case_without_tags() {
    let s = copy_of("books");
    change_doc(&s, EXPECT, "<!-- ea:expect hypotheses=4 cannot_tell=1 -->\n");
    remove(&s.root, &format!("{PUMP}/tags.json"));
    let lines = [
        format!("{PUMP}/tags.json: file: missing, a done case needs tags once lists/ exists\n"),
        format!("{MAP}: ea:begin methods: stale, run bin/ea write\n"),
        format!("{DOC}: ea:begin cases: stale, run bin/ea write\n"),
        format!("{DOC}: line 23: ea:expect hypotheses: the text was written for 4, the count is now 5\n"),
    ];
    assert_eq!(ea(&s.root, &["check"]), (1, lines.concat(), String::new()));
}

#[test]
fn when_a_file_does_not_read_the_check_says_what_it_did_not_judge() {
    let s = copy_of("books");
    change_doc(&s, EXPECT, "<!-- ea:expect hypotheses=4 cannot_tell=1 -->\n");
    put(&s.root, &format!("{PRESS}/case.json"), "{ \"id\":");
    let (code, out, err) = ea(&s.root, &["check"]);
    assert_eq!(code, 1);
    assert!(out.starts_with(&format!("{PRESS}/case.json: file: not valid JSON")), "{out}");
    assert!(!out.contains(DOC), "{out}");
    assert_eq!(err, "ea: the generated text and the pinned numbers were not judged, because a file does not read\n");
}

#[test]
fn write_stops_when_a_file_does_not_read() {
    let s = copy_of("books");
    put(&s.root, &format!("{PRESS}/case.json"), "{ \"id\":");
    remove(&s.root, INDEX);
    let (code, out, err) = ea(&s.root, &["write"]);
    assert_eq!((code, err.as_str()), (1, ""), "{out}");
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(out.starts_with(&format!("{PRESS}/case.json: file: not valid JSON")), "{out}");
    assert!(!s.root.join(INDEX).exists());
}

#[test]
fn designs_and_plans_are_not_scanned() {
    let s = copy_of("books");
    put(&s.root, "docs/superpowers/specs/x.md", "<!-- ea:begin cases -->\n");
    ok(&s);
}

#[test]
fn documents_in_the_root_and_under_docs_are_scanned() {
    for document in ["README.md", "docs/notes/deeper.md"] {
        let s = copy_of("books");
        put(&s.root, document, "<!-- ea:begin cases -->\n");
        assert_eq!(problems(&s), [format!("{document}: line 1: ea:begin cases is never closed")]);
    }
}

#[test]
fn other_folders_and_other_files_are_not_scanned() {
    let s = copy_of("books");
    put(&s.root, "cases/2026-01-05-pump-seal/report.md", "<!-- ea:begin cases -->\n");
    put(&s.root, "memory/note.md", "<!-- ea:begin cases -->\n");
    put(&s.root, "docs/notes.txt", "<!-- ea:begin cases -->\n");
    ok(&s);
}

#[test]
fn a_document_with_windows_line_ends_keeps_them_outside_its_blocks() {
    let s = copy_of("books");
    put(&s.root, "docs/other.md", "# Other\r\n\r\n<!-- ea:begin counts -->\r\n<!-- ea:end counts -->\r\nafter\r\n");
    assert_eq!(ea(&s.root, &["write"]), (0, "wrote docs/other.md\n".to_string(), String::new()));
    let text = read_to_string(s.root.join("docs/other.md")).unwrap();
    assert_eq!(text, format!("# Other\r\n\r\n<!-- ea:begin counts -->\r\n{COUNTS}<!-- ea:end counts -->\r\nafter\r\n"));
    ok(&s);
}
