//! `ea mcp --decide`: what a person decided on the desk of a closed case, saved from the page
//! (`save_answers`) and from the conversation (`ea_decide`), and the choices that are held while
//! they are not saved (`ea_hold`). Nothing else writes, and without the flag nothing does.

mod common;
use common::mcp::*;
use common::*;
use serde_json::{Value, json};

const CASE: &str = "2026-01-05-pump-seal";
const DAYS: &str = "Six days look like the leaks, but nobody reported one. What should we do with them?";
const LINE: &str = "A simple fixed alarm might do. Drag the line to where you would want to be called.";
const ASK: &str = "Ask the operator first";
const TEST: &str = "Test this line on new data";

fn with_the_desk() -> Scratch {
    let s = copy_of("books");
    with_desk(&s);
    s
}

/// An empty folder, which holds no books.
fn fresh_folder() -> Scratch {
    let s = copy_of("books");
    std::fs::remove_dir_all(&s.root).unwrap();
    std::fs::create_dir_all(&s.root).unwrap();
    s
}

/// One session with a server that takes decisions.
fn deciding(s: &Scratch, lines: &[String]) -> Vec<Value> {
    session(&s.root, &["mcp", "--decide"], lines).1
}

/// One call to a server that takes decisions: its text, and whether it is an error.
fn one(s: &Scratch, tool: &str, arguments: Value) -> (String, bool) {
    tool_text(&deciding(s, &[call(1, tool, arguments)]), 1)
}

fn file(s: &Scratch) -> std::path::PathBuf {
    s.root.join(DESK_CASE).join("decisions.json")
}

/// The whole path, as the server names a file: the agent may work in another folder.
fn real(path: &std::path::Path) -> String {
    path.canonicalize().unwrap().display().to_string()
}

fn written(s: &Scratch) -> Value {
    serde_json::from_str(&std::fs::read_to_string(file(s)).unwrap()).unwrap()
}

/// The entries of the file without their times, each of which must be one.
fn entries(s: &Scratch) -> Vec<Value> {
    let mut entries = written(s)["decisions"].as_array().unwrap().clone();
    for entry in &mut entries {
        let at = entry.as_object_mut().unwrap().shift_remove("at").unwrap();
        assert!(at.as_str().is_some_and(|at| at.len() == 20 && at.ends_with('Z')), "{at}");
    }
    entries
}

fn both_answers(seen: u64) -> Value {
    json!({"case": CASE, "seen": seen, "answers": [
        {"question": DAYS, "answer": ASK},
        {"question": LINE, "answer": TEST, "line": 0.33},
    ]})
}

// ---- what the server offers ----

#[test]
fn without_the_flag_nothing_writes() {
    let s = with_the_desk();
    let lines = [
        initialize(1),
        request(2, "tools/list", json!({})),
        call(3, "save_answers", both_answers(0)),
        call(4, "ea_decide", json!({})),
        call(5, "ea_hold", json!({"held": {}})),
    ];
    let (_, messages, _) = session(&s.root, &["mcp"], &lines);
    assert!(answer(&messages, 1)["result"]["instructions"].as_str().unwrap().contains("Every tool only reads; none changes a file."));
    assert_eq!(answer(&messages, 2)["result"]["tools"].as_array().unwrap().len(), 10);
    for id in 3..=5 {
        assert_eq!(error_code(&messages, json!(id)), -32602);
    }
    assert!(!file(&s).exists());
}

#[test]
fn with_the_flag_three_tools_more_are_offered() {
    let s = with_the_desk();
    let messages = deciding(
        &s,
        &[initialize(1), request(2, "tools/list", json!({})), request(3, "prompts/get", json!({"name": "equipment-preflight"}))],
    );
    let instructions = answer(&messages, 1)["result"]["instructions"].as_str().unwrap();
    assert!(!instructions.contains("Every tool only reads"), "{instructions}");
    assert!(instructions.contains("ea_decide") && instructions.contains("decisions.json"), "{instructions}");

    let tools = answer(&messages, 2)["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 13);
    let tool = |name: &str| tools.iter().find(|tool| tool["name"] == name).unwrap_or_else(|| panic!("no {name}"));
    for (name, seen_by, reads) in [("save_answers", "app", false), ("ea_decide", "model", false), ("ea_hold", "app", true)] {
        let tool = tool(name);
        assert_eq!(tool["_meta"], json!({"ui": {"visibility": [seen_by]}}), "{name}");
        assert_eq!(tool["annotations"]["readOnlyHint"], reads, "{name}");
        assert_eq!(tool["annotations"]["destructiveHint"], false, "{name}");
        assert_eq!(tool["inputSchema"]["additionalProperties"], false, "{name}");
        assert!(tool["inputSchema"]["properties"].get("root").is_none(), "{name} writes in the server's own root alone");
    }
    let answers = &tool("save_answers")["inputSchema"]["properties"]["answers"]["items"];
    assert_eq!(answers["properties"].as_object().unwrap().keys().collect::<Vec<_>>(), ["question", "answer", "line", "withdraw"]);
    assert_eq!(answers["required"], json!(["question"]));
    let decisions = &tool("ea_decide")["inputSchema"]["properties"]["decisions"]["items"];
    assert_eq!(decisions["properties"].as_object().unwrap().keys().collect::<Vec<_>>(), ["point", "choice", "line", "withdraw", "words"]);
    assert_eq!(decisions["required"], json!(["point", "words"]));
    let about = tool("ea_decide")["description"].as_str().unwrap();
    assert!(about.contains("Never decide for them, and never call it on your own judgement: ask first."), "{about}");
    assert!(tools.iter().filter(|tool| tool["annotations"]["readOnlyHint"] == false).count() == 2);
}

#[test]
fn the_configuration_passes_the_flag_on() {
    let s = with_the_desk();
    let (code, out, _) = ea(&s.root, &["mcp", "--decide", "--print-config", "json"]);
    assert_eq!(code, 0);
    let config: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(config["mcpServers"]["ea"]["args"][0], "mcp");
    assert!(config["mcpServers"]["ea"]["args"].as_array().unwrap().contains(&json!("--decide")), "{config}");
}

// ---- saving ----

#[test]
fn the_page_saves_what_was_chosen() {
    let s = with_the_desk();
    let messages = deciding(&s, &[call(1, "save_answers", both_answers(0))]);
    let (text, error) = tool_text(&messages, 1);
    assert!(!error, "{text}");
    assert!(text.ends_with(&format!("\nsaved in {}\n", real(&file(&s)))), "{text}");
    assert!(text.starts_with(&ea(&s.root, &["desk", CASE]).1), "{text}");
    assert_eq!(
        entries(&s),
        [
            json!({"point": "similar-days", "choice": "ask", "say": DAYS, "title": ASK, "via": "screen"}),
            json!({"point": "fixed-line", "choice": "test", "say": LINE, "title": TEST, "line": 0.33, "via": "screen"}),
        ]
    );
    assert_eq!(written(&s)["version"], 1);
    let data = desk_data(&messages, 1);
    assert_eq!((&data["seen"], &data["open"], &data["can_save"]), (&json!(2), &json!([]), &json!(true)));
    assert_eq!(ea(&s.root, &["check"]).0, 0);
    let list = ea(&s.root, &["desk"]).1;
    assert!(list.starts_with("only you can answer: 0\ndecided by the agent: 0\ndecided by you: 2\n"), "{list}");
}

#[test]
fn the_agent_saves_what_the_person_said() {
    let s = with_the_desk();
    let words = "운영자에게 먼저 물어봐";
    let (text, error) =
        one(&s, "ea_decide", json!({"case": "pump", "seen": 0, "decisions": [{"point": "similar-days", "choice": "ask", "words": words}]}));
    assert!(!error, "{text}");
    assert_eq!(entries(&s), [json!({"point": "similar-days", "choice": "ask", "say": DAYS, "title": ASK, "via": "chat", "words": words})]);
    assert!(std::fs::read_to_string(file(&s)).unwrap().contains(words), "kept as typed");
    assert!(std::fs::read_to_string(file(&s)).unwrap().ends_with("}\n"));
}

#[test]
fn a_decision_is_taken_back_and_made_again() {
    let s = with_the_desk();
    let lines = [
        call(1, "save_answers", both_answers(0)),
        call(2, "save_answers", json!({"case": CASE, "seen": 2, "answers": [{"question": LINE, "withdraw": true}]})),
        call(
            3,
            "ea_decide",
            json!({"case": CASE, "seen": 3, "decisions": [{"point": "fixed-line", "choice": "drop", "line": null, "words": "drop it"}]}),
        ),
    ];
    let messages = deciding(&s, &lines);
    assert_eq!(desk_data(&messages, 2)["open"], json!(["fixed-line"]));
    assert_eq!(desk_data(&messages, 3)["open"], json!([]));
    let entries = entries(&s);
    assert_eq!(entries[2], json!({"point": "fixed-line", "withdrawn": true, "via": "screen"}));
    assert_eq!(entries[3]["title"], "Drop the idea");
    assert_eq!(ea(&s.root, &["check"]).0, 0);
}

#[test]
fn times_never_go_backwards() {
    let s = with_the_desk();
    let later = "2999-01-01T00:00:00Z";
    let entry = json!({"at": later, "point": "fixed-line", "withdrawn": true, "via": "screen"});
    put(&s.root, &format!("{DESK_CASE}/decisions.json"), &json!({"version": 1, "decisions": [entry]}).to_string());
    let (text, error) = one(&s, "save_answers", json!({"case": CASE, "seen": 1, "answers": [{"question": DAYS, "answer": ASK}]}));
    assert!(!error, "{text}");
    assert_eq!(written(&s)["decisions"][1]["at"], later);
}

// ---- refusing ----

/// Each call is refused with this reason, and the file stays as it was, byte for byte.
fn refused(s: &Scratch, tool: &str, arguments: Value, reason: &str) {
    let before = std::fs::read(file(s)).ok();
    let (text, error) = one(s, tool, arguments.clone());
    assert!(error, "{arguments}: {text}");
    assert!(text.contains(reason), "{arguments}: {text}");
    assert_eq!(std::fs::read(file(s)).ok(), before, "{arguments}");
}

#[test]
fn a_save_that_does_not_fit_the_desk_writes_nothing() {
    let s = with_the_desk();
    let decide = |decisions: Value| json!({"case": CASE, "seen": 0, "decisions": decisions});
    let save = |answers: Value| json!({"case": CASE, "seen": 0, "answers": answers});
    let good = json!({"point": "similar-days", "choice": "ask", "words": "ask"});
    for decided in [false, true] {
        if decided {
            put(&s.root, &format!("{DESK_CASE}/decisions.json"), "{\"decisions\": [], \"version\": 1}");
        }
        for (decisions, reason) in [
            (json!([]), "there is nothing to save"),
            (
                json!([{"point": "gone", "choice": "ask", "words": "ask"}]),
                "no point \"gone\" on this desk; it has similar-days, fixed-line",
            ),
            (
                json!([{"point": "similar-days", "choice": "gone", "words": "ask"}]),
                "similar-days: no choice \"gone\"; it has ask, count, keep",
            ),
            (json!([good, good]), "similar-days is named twice"),
            (json!([{"point": "fixed-line", "choice": "test", "words": "ok"}]), "fixed-line: test needs a line, from 0.1 to 1"),
            (json!([{"point": "fixed-line", "choice": "drop", "line": 0.4, "words": "ok"}]), "fixed-line: drop takes no line"),
            (
                json!([{"point": "fixed-line", "choice": "test", "line": 1.2, "words": "ok"}]),
                "fixed-line: the line 1.2 does not lie from 0.1 to 1",
            ),
            (json!([{"point": "similar-days", "choice": "ask", "words": "  "}]), "similar-days: words is blank"),
            (
                json!([{"point": "similar-days", "withdraw": true, "words": "undo"}]),
                "similar-days: nothing is decided, so nothing can be taken back",
            ),
            (json!([{"point": "similar-days", "words": "hm"}]), "similar-days: give a choice, or withdraw"),
            (
                json!([{"point": "similar-days", "choice": "ask", "withdraw": true, "words": "hm"}]),
                "similar-days: give a choice, or withdraw",
            ),
            (json!([good, {"point": "fixed-line", "choice": "test", "words": "ok"}]), "fixed-line: test needs a line"),
        ] {
            refused(&s, "ea_decide", decide(decisions), reason);
        }
        refused(&s, "save_answers", save(json!([{"question": "Is it?", "answer": ASK}])), "no question \"Is it?\" on this desk");
        refused(&s, "save_answers", save(json!([{"question": DAYS, "answer": "Do nothing"}])), "similar-days: no answer \"Do nothing\"");
        refused(&s, "save_answers", both_answers(1), "seen is 1, and decisions.json has 0 entries");
    }
}

#[test]
fn a_case_that_cannot_be_decided_is_refused() {
    let s = with_the_desk();
    let on = |case: &str| json!({"case": case, "seen": 0, "answers": [{"question": DAYS, "answer": ASK}]});
    for (case, reason) in [
        ("2026-01-20-oven-ramp", "only a closed case has a desk"),
        ("2026-01-12-press-drift", "has no desk.json"),
        ("no-such", "no case matches"),
    ] {
        refused(&s, "save_answers", on(case), reason);
        assert!(!s.root.join(format!("cases/{case}/decisions.json")).exists(), "{case}");
    }
    put(&s.root, &format!("{DESK_CASE}/decisions.json"), "{\"version\": 1, \"decisions\": [");
    refused(&s, "save_answers", on(CASE), "decisions.json");
    put(&s.root, &format!("{DESK_CASE}/decisions.json"), "{\"version\": 1, \"decisions\": []}");
    put(&s.root, &format!("{DESK_CASE}/desk.json"), "{}");
    refused(&s, "save_answers", on(CASE), "desk.json");
}

#[test]
fn arguments_of_another_form_are_a_wrong_call() {
    let s = with_the_desk();
    let calls = [
        ("save_answers", json!({"case": CASE, "seen": 0})),
        ("save_answers", json!({"case": CASE, "answers": [{"question": DAYS, "answer": ASK}]})),
        ("save_answers", json!({"case": CASE, "seen": -1, "answers": [{"question": DAYS, "answer": ASK}]})),
        ("save_answers", json!({"case": CASE, "seen": 0, "answers": [{"answer": ASK}]})),
        ("save_answers", json!({"case": CASE, "seen": 0, "answers": [{"question": DAYS, "answer": ASK, "words": "x"}]})),
        ("save_answers", json!({"case": CASE, "seen": 0, "answers": [{"question": DAYS, "answer": ASK, "via": "chat"}]})),
        ("save_answers", json!({"case": CASE, "seen": 0, "answers": [{"question": DAYS, "answer": 3}]})),
        ("save_answers", json!({"case": CASE, "seen": 0, "answers": "ask"})),
        ("save_answers", json!({"case": CASE, "seen": 0, "answers": [{"question": DAYS, "answer": ASK}], "root": s.root})),
        ("ea_decide", json!({"case": CASE, "seen": 0, "decisions": [{"point": "similar-days", "choice": "ask"}]})),
        (
            "ea_decide",
            json!({"case": CASE, "seen": 0, "decisions": [{"point": "similar-days", "choice": "ask", "words": "x", "via": "screen"}]}),
        ),
        ("ea_hold", json!({"case": CASE})),
        ("ea_hold", json!({"held": "x"})),
        ("ea_hold", json!({"held": {"x": "x".repeat(16 * 1024)}})),
    ];
    let lines: Vec<String> = calls.iter().zip(1..).map(|((tool, arguments), id)| call(id, tool, arguments.clone())).collect();
    let messages = deciding(&s, &lines);
    for ((tool, arguments), id) in calls.iter().zip(1..) {
        assert_eq!(error_code(&messages, json!(id)), -32602, "{tool} {arguments}");
    }
    assert!(!file(&s).exists());
}

#[test]
fn a_page_left_open_does_not_undo_a_newer_decision() {
    let s = with_the_desk();
    let lines = [
        call(
            1,
            "ea_decide",
            json!({"case": CASE, "seen": 0, "decisions": [{"point": "fixed-line", "choice": "drop", "words": "no, drop the line"}]}),
        ),
        call(2, "save_answers", json!({"case": CASE, "seen": 0, "answers": [{"question": LINE, "answer": TEST, "line": 0.5}]})),
        call(3, "save_answers", both_answers(0)),
        call(4, "save_answers", json!({"case": CASE, "seen": 0, "answers": [{"question": DAYS, "answer": ASK}]})),
    ];
    let messages = deciding(&s, &lines);
    for id in [2, 3] {
        let (text, error) = tool_text(&messages, id);
        assert!(error, "{text}");
        assert!(
            text.contains("fixed-line was decided after the desk was read: Drop the idea; said in chat: \"no, drop the line\""),
            "{text}"
        );
    }
    assert!(!tool_text(&messages, 4).1);
    let choices: Vec<Value> = entries(&s).iter().map(|entry| entry["choice"].clone()).collect();
    assert_eq!(choices, ["drop", "ask"]);
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_written_is_said() {
    use std::os::unix::fs::PermissionsExt;
    let s = with_the_desk();
    let folder = s.root.join(DESK_CASE);
    let mode = |mode: u32| std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).unwrap();
    mode(0o555);
    let writable_anyway = std::fs::write(folder.join("probe"), "").is_ok();
    let (text, error) = one(&s, "save_answers", both_answers(0));
    let left: Vec<String> = std::fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    mode(0o755);
    if writable_anyway {
        return; // a user whom no permission stops
    }
    assert!(error && text.contains("decisions.json: cannot be written"), "{text}");
    assert!(!left.iter().any(|name| name.contains("decisions")), "{left:?}");
}

// ---- holding ----

#[test]
fn choices_not_saved_are_held_and_given_back() {
    let s = with_the_desk();
    let held = json!({"similar-days": {"choice": "count"}, "line": 0.5});
    let lines = [
        call(1, "ea_hold", json!({"case": CASE, "held": held})),
        call(2, "ea_hold", json!({"held": {"case": CASE}})),
        call(3, "ea_desk", json!({"case": "pump"})),
        call(4, "ea_desk", json!({})),
        call(5, "ea_desk", json!({"case": "press"})),
        call(6, "save_answers", json!({"case": CASE, "seen": 0, "answers": [{"question": DAYS, "answer": "Do nothing"}]})),
        call(7, "ea_desk", json!({"case": CASE})),
        call(8, "save_answers", both_answers(0)),
        call(9, "ea_desk", json!({"case": CASE})),
        call(10, "ea_desk", json!({})),
    ];
    let messages = deciding(&s, &lines);
    assert!(!tool_text(&messages, 1).1);
    assert_eq!(desk_data(&messages, 3)["held"], held);
    assert!(!tool_text(&messages, 3).0.contains("count\""), "the agent is not told");
    assert_eq!(desk_data(&messages, 4)["held"], json!({"case": CASE}));
    assert_eq!(desk_data(&messages, 5)["held"], json!(null));
    assert_eq!(desk_data(&messages, 7)["held"], held, "a save that is refused lets go of nothing");
    assert_eq!(desk_data(&messages, 8)["held"], json!(null));
    assert_eq!(desk_data(&messages, 9)["held"], json!(null));
    assert_eq!(desk_data(&messages, 10)["held"], json!({"case": CASE}));
    let after = deciding(&s, &[call(1, "ea_hold", json!({"case": CASE, "held": held}))]);
    assert!(!tool_text(&after, 1).1);
    assert_eq!(entries(&s).len(), 2, "holding writes nothing");
}

#[test]
fn deciding_by_talking_leaves_the_choices_on_the_page() {
    let s = with_the_desk();
    let held = json!({"answers": {"similar-days": {"choice": "count"}}});
    let decided = json!({"case": CASE, "seen": 0, "decisions": [{"point": "fixed-line", "choice": "drop", "words": "drop it"}]});
    let lines =
        [call(1, "ea_hold", json!({"case": CASE, "held": held})), call(2, "ea_decide", decided), call(3, "ea_desk", json!({"case": CASE}))];
    let messages = deciding(&s, &lines);
    assert!(!tool_text(&messages, 2).1);
    assert_eq!(desk_data(&messages, 3)["held"], held, "the page settles what is left of it");
}

#[test]
fn an_empty_hold_lets_go() {
    let s = with_the_desk();
    let lines =
        [call(1, "ea_hold", json!({"held": {"case": CASE}})), call(2, "ea_hold", json!({"held": {}})), call(3, "ea_desk", json!({}))];
    assert_eq!(desk_data(&deciding(&s, &lines), 3)["held"], json!(null));
}

#[test]
fn the_desk_of_another_root_cannot_be_saved_here() {
    let (here, there) = (with_the_desk(), with_the_desk());
    let lines = [
        call(1, "ea_hold", json!({"case": CASE, "held": {"a": 1}})),
        call(2, "ea_desk", json!({"case": CASE, "root": there.root})),
        call(3, "ea_desk", json!({"case": CASE, "root": here.root})),
    ];
    let messages = deciding(&here, &lines);
    let other = desk_data(&messages, 2);
    assert_eq!((&other["can_save"], &other["held"]), (&json!(false), &json!(null)));
    assert_eq!(other["root"], json!(there.root));
    let own = desk_data(&messages, 3);
    assert_eq!((&own["can_save"], &own["held"], &own["root"]), (&json!(true), &json!({"a": 1}), &json!(null)));
    assert_eq!(own["path"], json!(std::path::Path::new(&real(&here.root)).join(DESK_CASE).join("decisions.json").display().to_string()));
    // The agent is told too, or it would decide here what it read there.
    let (text, _) = tool_text(&messages, 2);
    assert!(text.contains("nothing on this desk can be decided here") && text.contains(&real(&here.root)), "{text}");
    assert!(!tool_text(&messages, 3).0.contains("can be decided here"));
}

#[test]
fn a_server_without_books_of_its_own_saves_nothing() {
    let (nowhere, there) = (fresh_folder(), with_the_desk());
    let lines = [call(1, "ea_desk", json!({"case": CASE, "root": there.root})), call(2, "ea_desk", json!({"root": there.root}))];
    let messages = session(&nowhere.root, &["mcp", "--decide"], &lines).1;
    for id in [1, 2] {
        let data = desk_data(&messages, id);
        assert_eq!((&data["can_save"], &data["root"]), (&json!(false), &json!(there.root)), "the page reads the same books again");
        assert!(tool_text(&messages, id).0.contains("can be decided here"));
    }
}

#[test]
fn two_savers_wait_for_each_other() {
    let s = with_the_desk();
    // On Windows nobody else can read a locked file, so there it is not one of the books.
    let turn = if cfg!(windows) {
        let name = format!("ea-{CASE}.lock");
        std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(std::env::temp_dir().join(name))
    } else {
        std::fs::File::open(s.root.join(DESK_CASE).join("desk.json"))
    };
    let turn = turn.unwrap();
    turn.lock().unwrap();
    let (text, error) = std::thread::scope(|scope| {
        let saving = scope.spawn(|| one(&s, "save_answers", both_answers(0)));
        std::thread::sleep(std::time::Duration::from_millis(700));
        assert!(!file(&s).exists(), "it waits for the other");
        let (text, error) = one(&s, "ea_desk", json!({"case": CASE}));
        assert!(!error, "the desk is read while another saves: {text}");
        let other = json!({"at": "2026-01-01T00:00:00Z", "point": "fixed-line", "choice": "drop", "say": LINE, "title": "Drop the idea", "via": "screen"});
        put(&s.root, &format!("{DESK_CASE}/decisions.json"), &json!({"version": 1, "decisions": [other]}).to_string());
        turn.unlock().unwrap();
        saving.join().unwrap()
    });
    assert!(error && text.contains("fixed-line was decided after the desk was read"), "{text}");
    assert_eq!(entries(&s).len(), 1);
}

// ---- in Korean ----

const DAYS_KO: &str = "엿새가 누수가 난 날과 비슷한데 신고는 없었습니다. 이 엿새를 어떻게 할까요?";
const LINE_KO: &str = "고정 알람선 하나로 충분할 수도 있습니다. 연락을 받고 싶은 높이로 선을 끌어 주세요.";

#[test]
fn an_answer_chosen_in_korean_is_kept_in_korean() {
    let s = copy_of("books");
    with_desk_in_korean(&s);
    let answers = json!({"case": CASE, "seen": 0, "answers": [
        {"question": DAYS_KO, "answer": "작업자에게 먼저 묻는다"},
        {"question": LINE, "answer": TEST, "line": 0.33},
    ]});
    let (text, error) = one(&s, "save_answers", answers);
    assert!(!error, "{text}");
    assert_eq!(
        entries(&s),
        [
            json!({"point": "similar-days", "choice": "ask", "say": DAYS_KO, "title": "작업자에게 먼저 묻는다", "via": "screen"}),
            json!({"point": "fixed-line", "choice": "test", "say": LINE, "title": TEST, "line": 0.33, "via": "screen"}),
        ]
    );
    assert_eq!(ea(&s.root, &["check"]).0, 0);
    let back = json!({"case": CASE, "seen": 2, "answers": [{"question": LINE_KO, "withdraw": true}]});
    let (text, error) = one(&s, "save_answers", back);
    assert!(!error, "{text}");
    let last = entries(&s).pop().unwrap();
    assert_eq!(last, json!({"point": "fixed-line", "withdrawn": true, "via": "screen"}));
}

#[test]
fn a_question_and_its_answer_are_of_one_language() {
    let s = copy_of("books");
    with_desk_in_korean(&s);
    let save = |question: &str, answer: &str| json!({"case": CASE, "seen": 0, "answers": [{"question": question, "answer": answer}]});
    refused(&s, "save_answers", save(DAYS_KO, ASK), "similar-days: no answer \"Ask the operator first\"; it has 작업자에게 먼저 묻는다");
    refused(&s, "save_answers", save(DAYS, "누수로 센다"), "similar-days: no answer \"누수로 센다\"; it has Ask the operator first");
}

#[test]
fn the_language_chosen_on_one_page_is_given_to_the_next() {
    let s = copy_of("books");
    with_desk_in_korean(&s);
    let held = json!({"answers": {}, "lines": {"fixed-line": 0.5}});
    let messages = deciding(
        &s,
        &[
            call(1, "ea_desk", json!({})),
            call(2, "ea_hold", json!({"case": CASE, "held": held})),
            call(3, "ea_hold", json!({"lang": "ko"})),
            call(4, "ea_desk", json!({})),
            call(5, "ea_hold", json!({"case": CASE, "held": held})),
            call(6, "ea_desk", json!({"case": CASE})),
        ],
    );
    let lang = |id: u64| desk_data(&messages, id)["lang"].clone();
    assert_eq!((lang(1), lang(4), lang(6)), (json!(null), json!("ko"), json!("ko")));
    assert_eq!(desk_data(&messages, 6)["held"], held, "a language lets go of no choice");
}
