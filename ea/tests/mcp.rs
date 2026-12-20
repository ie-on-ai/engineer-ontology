//! `ea mcp`: a Model Context Protocol server over standard input and output, one JSON-RPC 2.0
//! message a line. Every line it writes is a message, and nothing else reaches standard output.
//! It starts outside any repository: the guides are read from a folder of their own, and the
//! tools that read books take a root, from the command line, from the call, or from where it
//! started. `ea mcp --print-config` prints what an AI tool needs to start it.

mod common;
use common::mcp::*;
use common::*;
use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The guides the tests give the server: a made-up workbench's.
fn guides() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/guides")
}

/// An empty folder that no repository holds, to start the server in.
fn nowhere() -> Scratch {
    static FOLDERS: AtomicUsize = AtomicUsize::new(0);
    let n = FOLDERS.fetch_add(1, Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!("ea-mcp-nowhere-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    Scratch { root }
}

#[test]
fn initialize_answers_with_the_server_and_its_capabilities() {
    let here = nowhere();
    let (code, messages, _) = session(&here.root, &["mcp"], &[initialize(1)]);
    assert_eq!(code, 0);
    assert_eq!(messages.len(), 1, "{messages:#?}");
    let result = &answer(&messages, 1)["result"];
    assert_eq!(result["protocolVersion"], "2025-03-26");
    assert_eq!(result["serverInfo"], json!({"name": "ea", "version": env!("CARGO_PKG_VERSION")}));
    assert_eq!(result["capabilities"], json!({"tools": {}, "resources": {}, "prompts": {}}));
    assert!(result["instructions"].as_str().is_some_and(|text| text.contains("ea_check")), "{result}");
    let what_needs_me = "When the person asks what needs them (\"what needs me?\", \"what do I need to do today?\"), call ea_desk";
    assert!(result["instructions"].as_str().is_some_and(|text| text.contains(what_needs_me)), "{result}");
}

#[test]
fn initialize_echoes_a_known_version_and_offers_its_own_for_another() {
    let here = nowhere();
    let old = request(1, "initialize", json!({"protocolVersion": "2024-11-05", "capabilities": {}}));
    let new = request(2, "initialize", json!({"protocolVersion": "2099-01-01", "capabilities": {}}));
    let (_, messages, _) = session(&here.root, &["mcp"], &[old, new]);
    assert_eq!(answer(&messages, 1)["result"]["protocolVersion"], "2024-11-05");
    assert_eq!(answer(&messages, 2)["result"]["protocolVersion"], "2025-03-26");
}

#[test]
fn notifications_and_empty_lines_get_no_answer_and_ping_gets_an_empty_one() {
    let here = nowhere();
    let lines = [
        initialize(1),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string(),
        String::new(),
        "   ".to_string(),
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 1}}).to_string(),
        json!({"jsonrpc": "2.0", "method": "no/such/notification"}).to_string(),
        request(2, "ping", json!({})),
        json!({"jsonrpc": "2.0", "id": "three", "method": "ping"}).to_string(),
    ];
    let (code, messages, _) = session(&here.root, &["mcp"], &lines);
    assert_eq!(code, 0);
    assert_eq!(messages.len(), 3, "{messages:#?}");
    assert_eq!(answer(&messages, 2)["result"], json!({}));
    let three: Vec<&Value> = messages.iter().filter(|message| message["id"] == "three").collect();
    assert_eq!(three[0]["result"], json!({}));
}

#[test]
fn the_errors_of_the_protocol_have_their_codes() {
    let here = nowhere();
    let lines = [
        "this is not json".to_string(),
        "{\"jsonrpc\": \"2.0\", \"id\": 9, ".to_string(),
        json!({"jsonrpc": "2.0", "id": 1, "method": "no/such/method"}).to_string(),
        json!({"jsonrpc": "1.0", "id": 2, "method": "ping"}).to_string(),
        json!({"jsonrpc": "2.0", "id": 3}).to_string(),
        json!({"jsonrpc": "2.0", "id": 4, "method": 7}).to_string(),
        "[]".to_string(),
        "42".to_string(),
        call(5, "no_such_tool", json!({})),
        request(6, "tools/call", json!({})),
        call(7, "ea_show", json!({})),
        call(8, "ea_show", json!({"case": 3})),
        call(10, "ea_methods", json!({"no_such_argument": true})),
        request(11, "resources/read", json!({"uri": "ontology://guide/no-such-guide"})),
        request(12, "prompts/get", json!({"name": "no-such-prompt"})),
        call(13, "ea_read_guide", json!({})),
        call(14, "ea_read_guide", json!({"id": "../README"})),
        call(15, "ea_like", json!({"all": true})),
        call(16, "ea_lessons", json!({"question": 9})),
        call(17, "ea_lessons", json!({"verdict": "maybe"})),
        call(18, "ea_lessons", json!({"json": true, "md": true})),
        request(19, "tools/call", json!({"name": "ea_check", "arguments": [1]})),
    ];
    let (code, messages, _) = session(&here.root, &["mcp", "--guides", guides().to_str().unwrap()], &lines);
    assert_eq!(code, 0);
    let nulls: Vec<i64> =
        messages.iter().filter(|message| message["id"].is_null()).map(|message| message["error"]["code"].as_i64().unwrap()).collect();
    assert_eq!(nulls, [-32700, -32700, -32600, -32600], "{messages:#?}");
    assert_eq!(error_code(&messages, json!(1)), -32601);
    for id in [2, 3, 4] {
        assert_eq!(error_code(&messages, json!(id)), -32600, "{id}");
    }
    for id in [5, 6, 7, 8, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19] {
        assert_eq!(error_code(&messages, json!(id)), -32602, "{id}");
    }
}

#[test]
fn a_batch_is_answered_by_a_batch() {
    let here = nowhere();
    let batch = json!([
        {"jsonrpc": "2.0", "id": 1, "method": "ping"},
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 2, "method": "no/such/method"}
    ]);
    let mut child = Command::new(env!("CARGO_BIN_EXE_ea"))
        .arg("mcp")
        .current_dir(&here.root)
        .env_remove("EA_ROOT")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(format!("{batch}\n").as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 1, "{stdout}");
    let answers: Value = serde_json::from_str(lines[0]).unwrap();
    let answers = answers.as_array().unwrap();
    assert_eq!(answers.len(), 2, "{stdout}");
    assert_eq!(answers[0]["result"], json!({}));
    assert_eq!(answers[1]["error"]["code"], -32601);
}

const TOOLS: [&str; 10] = [
    "ea_check",
    "ea_coverage",
    "ea_desk",
    "ea_hypotheses",
    "ea_lessons",
    "ea_like",
    "ea_list_guides",
    "ea_methods",
    "ea_read_guide",
    "ea_show",
];

#[test]
fn tools_list_names_the_ten_read_only_tools_with_their_schemas() {
    let here = nowhere();
    let (_, messages, _) = session(&here.root, &["mcp"], &[initialize(1), request(2, "tools/list", json!({}))]);
    let tools = answer(&messages, 2)["result"]["tools"].as_array().unwrap().clone();
    let mut names: Vec<&str> = tools.iter().map(|tool| tool["name"].as_str().unwrap()).collect();
    names.sort();
    assert_eq!(names, TOOLS);
    for tool in &tools {
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
        assert!(tool["description"].as_str().is_some_and(|text| !text.is_empty()), "{tool}");
        assert_eq!(tool["annotations"]["readOnlyHint"], true, "{tool}");
        let screen = if tool["name"] == "ea_desk" { json!({"ui": {"resourceUri": "ui://ea/desk"}}) } else { Value::Null };
        assert_eq!(tool["_meta"], screen, "{tool}");
    }
    let show = tools.iter().find(|tool| tool["name"] == "ea_show").unwrap();
    assert_eq!(show["inputSchema"]["required"], json!(["case"]));
    assert!(show["inputSchema"]["properties"]["root"].is_object(), "{show}");
    let lessons = tools.iter().find(|tool| tool["name"] == "ea_lessons").unwrap();
    for option in ["question", "group", "machine", "fails", "method", "part", "hold_back", "faults_from", "tick", "limit_kind", "kind"] {
        assert!(lessons["inputSchema"]["properties"][option].is_object(), "{option}: {lessons}");
    }
    for option in ["verdict", "status", "text", "json", "md", "root"] {
        assert!(lessons["inputSchema"]["properties"][option].is_object(), "{option}: {lessons}");
    }
    let like = tools.iter().find(|tool| tool["name"] == "ea_like").unwrap();
    for option in ["machine", "group", "fails", "record", "text", "all", "root"] {
        assert!(like["inputSchema"]["properties"][option].is_object(), "{option}: {like}");
    }
    let methods = tools.iter().find(|tool| tool["name"] == "ea_methods").unwrap();
    for option in ["for", "not_yet", "json", "root"] {
        assert!(methods["inputSchema"]["properties"][option].is_object(), "{option}: {methods}");
    }
}

/// The guides of the fixture, by id, as `ea_list_guides` and `resources/list` give them.
const GUIDE_IDS: [&str; 4] = ["docs/casebook", "docs/five-questions", "rules/measuring", "skill/equipment-analysis"];

#[test]
fn the_guides_are_listed_and_read_outside_any_repository() {
    let here = nowhere();
    let lines = [
        initialize(1),
        call(2, "ea_list_guides", json!({})),
        call(3, "ea_read_guide", json!({"id": "docs/five-questions"})),
        call(4, "ea_read_guide", json!({"id": "ontology://guide/skill/equipment-analysis"})),
        call(5, "ea_check", json!({})),
        call(6, "ea_show", json!({"case": "pump"})),
        request(7, "resources/list", json!({})),
        request(8, "resources/read", json!({"uri": "ontology://guide/rules/measuring"})),
    ];
    let (code, messages, _) = session(&here.root, &["mcp", "--guides", guides().to_str().unwrap()], &lines);
    assert_eq!(code, 0);

    let (listed, error) = tool_text(&messages, 2);
    assert!(!error, "{listed}");
    let listed: Value = serde_json::from_str(&listed).unwrap();
    let ids: Vec<&str> = listed.as_array().unwrap().iter().map(|guide| guide["id"].as_str().unwrap()).collect();
    assert_eq!(ids, GUIDE_IDS);
    let titles: Vec<&str> = listed.as_array().unwrap().iter().map(|guide| guide["title"].as_str().unwrap()).collect();
    assert_eq!(titles, ["Casebook", "The five questions", "Measuring guide", "Equipment analysis"]);
    assert_eq!(listed[3]["uri"], "ontology://guide/skill/equipment-analysis");

    let (five, error) = tool_text(&messages, 3);
    assert!(!error);
    assert_eq!(five, std::fs::read_to_string(guides().join("docs/five-questions.md")).unwrap());
    let (skill, error) = tool_text(&messages, 4);
    assert!(!error);
    assert!(skill.starts_with("---\nname: equipment-analysis"), "{skill}");

    for id in [5, 6] {
        let (text, error) = tool_text(&messages, id);
        assert!(error, "{text}");
        assert!(text.contains("root"), "{text}");
    }

    let resources = answer(&messages, 7)["result"]["resources"].as_array().unwrap().clone();
    let uris: Vec<&str> = resources.iter().map(|resource| resource["uri"].as_str().unwrap()).collect();
    let expected: Vec<String> = GUIDE_IDS.iter().map(|id| format!("ontology://guide/{id}")).collect();
    assert_eq!(uris, expected);
    assert!(resources.iter().all(|resource| resource["mimeType"] == "text/markdown"));
    assert_eq!(resources[2]["name"], "rules/measuring");
    assert_eq!(resources[2]["title"], "Measuring guide");

    let contents = answer(&messages, 8)["result"]["contents"].as_array().unwrap().clone();
    assert_eq!(contents.len(), 1);
    assert_eq!(contents[0]["uri"], "ontology://guide/rules/measuring");
    assert_eq!(contents[0]["mimeType"], "text/markdown");
    assert_eq!(contents[0]["text"], std::fs::read_to_string(guides().join("rules/measuring.md")).unwrap());
}

#[test]
fn the_guides_folder_may_come_from_the_environment() {
    let here = nowhere();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ea"))
        .arg("mcp")
        .current_dir(&here.root)
        .env_remove("EA_ROOT")
        .env("EA_GUIDES_DIR", guides())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(format!("{}\n", call(1, "ea_list_guides", json!({}))).as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    let message: Value = serde_json::from_str(String::from_utf8(out.stdout).unwrap().trim()).unwrap();
    let listed: Value = serde_json::from_str(message["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(listed.as_array().unwrap().len(), GUIDE_IDS.len(), "{listed}");
}

#[test]
fn the_guides_beside_the_program_are_found_without_being_named() {
    let bench = nowhere();
    let bin = bench.root.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let program = bin.join(if cfg!(windows) { "ea.exe" } else { "ea" });
    std::fs::copy(env!("CARGO_BIN_EXE_ea"), &program).unwrap();
    put(&bin, "workbench/docs/casebook.md", "# A casebook beside the program\n");
    put(&bench.root, "docs/workflow.md", "# Workflow one folder up\n");
    let here = bench.root.join("elsewhere");
    std::fs::create_dir_all(&here).unwrap();
    let (_, messages, _) = session_in(&program, &here, &["mcp"], &[call(1, "ea_list_guides", json!({}))]);
    let (listed, error) = tool_text(&messages, 1);
    assert!(!error, "{listed}");
    let listed: Value = serde_json::from_str(&listed).unwrap();
    assert_eq!(
        listed,
        json!([
            {"id": "docs/casebook", "title": "A casebook beside the program", "uri": "ontology://guide/docs/casebook"},
            {"id": "docs/workflow", "title": "Workflow one folder up", "uri": "ontology://guide/docs/workflow"}
        ])
    );
}

#[test]
fn a_guide_named_first_wins_over_one_of_the_same_id_in_the_repository() {
    let books = copy_of("books");
    let (_, messages, _) = session(&books.root, &["mcp", "--guides", guides().to_str().unwrap()], &[call(1, "ea_list_guides", json!({}))]);
    let (listed, _) = tool_text(&messages, 1);
    let listed: Value = serde_json::from_str(&listed).unwrap();
    let pairs: Vec<(&str, &str)> =
        listed.as_array().unwrap().iter().map(|guide| (guide["id"].as_str().unwrap(), guide["title"].as_str().unwrap())).collect();
    assert_eq!(
        pairs,
        [
            ("docs/casebook", "Casebook"),
            ("docs/five-questions", "The five questions"),
            ("docs/method-map", "A made-up method map"),
            ("docs/summary", "A made-up summary"),
            ("rules/measuring", "Measuring guide"),
            ("rules/working", "Working"),
            ("skill/equipment-analysis", "Equipment analysis"),
        ]
    );
}

#[cfg(unix)]
#[test]
fn a_link_that_leaves_the_guides_folder_is_not_a_guide() {
    let copy = copy_of("guides");
    put(&copy.root.with_extension("outside"), "secret.md", "# Outside\n");
    std::os::unix::fs::symlink(copy.root.with_extension("outside").join("secret.md"), copy.root.join("docs/escape.md")).unwrap();
    std::os::unix::fs::symlink(copy.root.join("docs/casebook.md"), copy.root.join("docs/inside.md")).unwrap();
    let (_, messages, _) = session(&copy.root, &["mcp", "--guides", copy.root.to_str().unwrap()], &[call(1, "ea_list_guides", json!({}))]);
    let _ = std::fs::remove_dir_all(copy.root.with_extension("outside"));
    let (listed, _) = tool_text(&messages, 1);
    let listed: Value = serde_json::from_str(&listed).unwrap();
    let ids: Vec<&str> = listed.as_array().unwrap().iter().map(|guide| guide["id"].as_str().unwrap()).collect();
    assert!(!ids.contains(&"docs/escape"), "{ids:?}");
    assert!(ids.contains(&"docs/inside"), "{ids:?}");
}

#[test]
fn the_preflight_prompt_is_listed_and_given() {
    let here = nowhere();
    let lines = [
        request(1, "prompts/list", json!({})),
        request(2, "prompts/get", json!({"name": "equipment-preflight"})),
        request(
            3,
            "prompts/get",
            json!({"name": "equipment-preflight", "arguments": {"case": "2026-01-05-pump-seal", "question": "Does the seal leak?"}}),
        ),
    ];
    let (_, messages, _) = session(&here.root, &["mcp"], &lines);
    let prompts = answer(&messages, 1)["result"]["prompts"].as_array().unwrap().clone();
    assert_eq!(prompts.len(), 1);
    assert_eq!(prompts[0]["name"], "equipment-preflight");
    let arguments: Vec<(&str, bool)> = prompts[0]["arguments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|argument| (argument["name"].as_str().unwrap(), argument["required"].as_bool().unwrap()))
        .collect();
    assert_eq!(arguments, [("case", false), ("question", false)]);

    for id in [2, 3] {
        let result = &answer(&messages, id)["result"];
        let messages = result["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0]["role"], "user");
        assert_eq!(messages[0]["content"]["type"], "text");
        let text = messages[0]["content"]["text"].as_str().unwrap();
        for tool in ["ea_check", "ea_methods", "ea_like", "ea_lessons", "ea_hypotheses", "five questions", "casebook", "rules"] {
            assert!(text.contains(tool), "{tool}: {text}");
        }
    }
    let given = answer(&messages, 3)["result"]["messages"][0]["content"]["text"].as_str().unwrap();
    assert!(given.contains("2026-01-05-pump-seal") && given.contains("Does the seal leak?"), "{given}");
}

/// Each tool that reads the books, its arguments, and the command line that prints the same.
fn repo_calls() -> Vec<(&'static str, Value, Vec<&'static str>)> {
    vec![
        ("ea_check", json!({}), vec!["check"]),
        ("ea_methods", json!({}), vec!["methods"]),
        ("ea_methods", json!({"for": "pump-a", "json": true}), vec!["methods", "--for", "pump-a", "--json"]),
        ("ea_methods", json!({"not_yet": true}), vec!["methods", "--not-yet"]),
        ("ea_like", json!({"machine": ["pump"]}), vec!["like", "--machine", "pump"]),
        ("ea_like", json!({"machine": "pump", "all": true}), vec!["like", "--machine", "pump", "--all"]),
        ("ea_like", json!({"text": "seal leak"}), vec!["like", "--text", "seal leak"]),
        ("ea_like", json!({"record": "pump-a"}), vec!["like", "--record", "pump-a"]),
        ("ea_lessons", json!({}), vec!["lessons"]),
        ("ea_lessons", json!({"md": true}), vec!["lessons", "--md"]),
        ("ea_hypotheses", json!({}), vec!["hypotheses"]),
        ("ea_hypotheses", json!({"verdict": "supported", "json": true}), vec!["hypotheses", "--verdict", "supported", "--json"]),
        ("ea_hypotheses", json!({"question": 2, "machine": "pump"}), vec!["hypotheses", "--question", "2", "--machine", "pump"]),
        ("ea_show", json!({"case": "pump"}), vec!["show", "pump"]),
        ("ea_desk", json!({}), vec!["desk"]),
        ("ea_desk", json!({"case": "press"}), vec!["desk", "press"]),
        ("ea_coverage", json!({}), vec!["coverage"]),
        ("ea_coverage", json!({"json": true}), vec!["coverage", "--json"]),
    ]
}

#[test]
fn every_repository_tool_answers_as_its_command_line_does() {
    let books = copy_of("books");
    let calls = repo_calls();
    let mut lines = vec![initialize(1)];
    lines.extend(calls.iter().enumerate().map(|(n, (tool, arguments, _))| call(n as u64 + 2, tool, arguments.clone())));
    let (code, messages, _) = session(&books.root, &["mcp"], &lines);
    assert_eq!(code, 0);
    assert_eq!(messages.len(), lines.len(), "{messages:#?}");
    for (n, (tool, arguments, args)) in calls.iter().enumerate() {
        let (text, error) = tool_text(&messages, n as u64 + 2);
        let (cli_code, cli_out, cli_err) = ea(&books.root, args);
        assert_eq!(cli_code, 0, "{args:?}: {cli_out}");
        assert!(!error, "{tool} {arguments}: {text}");
        assert_eq!(text, cli_out + &cli_err, "{tool} {arguments}");
    }
}

#[test]
fn a_root_given_in_the_call_is_read_from_outside_any_repository() {
    let books = copy_of("books");
    let here = nowhere();
    let root = books.root.to_str().unwrap();
    let lines = [
        call(1, "ea_check", json!({"root": root})),
        call(2, "ea_show", json!({"case": "pump", "root": root})),
        call(3, "ea_check", json!({"root": here.root.to_str().unwrap()})),
    ];
    let (_, messages, _) = session(&here.root, &["mcp"], &lines);
    let (text, error) = tool_text(&messages, 1);
    assert!(!error, "{text}");
    assert_eq!(text, "books ok (2 done, 1 in progress)\n");
    let (text, error) = tool_text(&messages, 2);
    assert!(!error);
    assert_eq!(text, ea(&books.root, &["show", "pump"]).1);
    let (text, error) = tool_text(&messages, 3);
    assert!(error);
    assert!(text.contains("not a repository root"), "{text}");
}

#[test]
fn a_root_from_the_command_line_is_the_default_and_a_wrong_one_does_not_stop_the_server() {
    let books = copy_of("books");
    let here = nowhere();
    let (code, messages, _) = session(&here.root, &["--root", books.root.to_str().unwrap(), "mcp"], &[call(1, "ea_check", json!({}))]);
    assert_eq!(code, 0);
    assert_eq!(tool_text(&messages, 1), ("books ok (2 done, 1 in progress)\n".to_string(), false));

    let wrong = here.root.join("no-such-folder");
    let lines = [initialize(1), call(2, "ea_check", json!({})), call(3, "ea_check", json!({"root": books.root.to_str().unwrap()}))];
    let (code, messages, stderr) = session(&here.root, &["--root", wrong.to_str().unwrap(), "mcp"], &lines);
    assert_eq!(code, 0, "{stderr}");
    assert!(answer(&messages, 1)["result"].is_object());
    let (text, error) = tool_text(&messages, 2);
    assert!(error && text.contains("--root"), "{text}");
    assert!(!tool_text(&messages, 3).1);
}

#[test]
fn a_tool_that_fails_says_why_and_the_server_goes_on() {
    let books = copy_of("books");
    let lines = [
        call(1, "ea_like", json!({"machine": "no-such-kind"})),
        call(2, "ea_show", json!({"case": "no-such-case"})),
        call(3, "ea_methods", json!({"for": "no-such-record"})),
        call(4, "ea_lessons", json!({"status": "testing"})),
        request(5, "ping", json!({})),
    ];
    let (code, messages, stderr) = session(&books.root, &["mcp"], &lines);
    assert_eq!(code, 0);
    assert_eq!(stderr, "", "a tool's words go to its result, not to standard error");
    let expect = [
        (1, "--machine: \"no-such-kind\" is not on lists/equipment.json"),
        (2, "no case matches \"no-such-case\""),
        (3, "--for: no record named \"no-such-record\" in datasets/"),
        (4, "only ea cases lists it"),
    ];
    for (id, said) in expect {
        let (text, error) = tool_text(&messages, id);
        assert!(error, "{id}: {text}");
        assert!(text.contains(said), "{id}: {text}");
    }
    assert_eq!(answer(&messages, 5)["result"], json!({}));
}

#[test]
fn a_check_that_finds_problems_gives_them_as_an_error() {
    let books = copy_of("books");
    remove(&books.root, "lists/methods.json");
    let (_, messages, _) = session(&books.root, &["mcp"], &[call(1, "ea_check", json!({}))]);
    let (text, error) = tool_text(&messages, 1);
    assert!(error, "{text}");
    let (_, out, err) = ea(&books.root, &["check"]);
    assert_eq!(text, out + &err);
}

#[test]
fn the_config_is_printed_for_each_tool_outside_any_repository() {
    let here = nowhere();
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_ea"))
            .args(args)
            .current_dir(&here.root)
            .env_remove("EA_ROOT")
            .env_remove("EA_GUIDES_DIR")
            .output()
            .unwrap();
        (out.status.code().unwrap_or(-1), String::from_utf8(out.stdout).unwrap(), String::from_utf8_lossy(&out.stderr).into_owned())
    };
    let program = Path::new(env!("CARGO_BIN_EXE_ea")).canonicalize().unwrap();
    let program = program.to_str().unwrap();

    let (code, json_out, stderr) = run(&["mcp", "--print-config", "json"]);
    assert_eq!(code, 0, "{stderr}");
    let config: Value = serde_json::from_str(&json_out).unwrap();
    assert_eq!(config, json!({"mcpServers": {"ea": {"command": program, "args": ["mcp"]}}}));

    let (code, claude, _) = run(&["mcp", "--print-config", "claude-code"]);
    assert_eq!(code, 0);
    assert!(claude.contains("claude mcp add ea -- "), "{claude}");
    assert!(claude.contains(".mcp.json") && claude.contains("\"mcpServers\""), "{claude}");
    assert!(!claude.contains("[mcp_servers.ea]"), "{claude}");

    let (code, codex, _) = run(&["mcp", "--print-config", "codex"]);
    assert_eq!(code, 0);
    assert!(codex.contains("~/.codex/config.toml"), "{codex}");
    assert!(codex.contains("[mcp_servers.ea]\n"), "{codex}");
    assert!(codex.contains(&format!("command = {}\n", json!(program))), "{codex}");
    assert!(codex.contains("args = [\"mcp\"]\n"), "{codex}");

    let (code, antigravity, _) = run(&["mcp", "--print-config", "antigravity"]);
    assert_eq!(code, 0);
    assert!(antigravity.contains("Antigravity") && antigravity.contains("\"mcpServers\""), "{antigravity}");

    for args in [&["mcp", "--print-config"][..], &["mcp", "--print-config", "all"]] {
        let (code, all, _) = run(args);
        assert_eq!(code, 0);
        assert!(all.contains("Claude Code") && all.contains("Codex") && all.contains("Antigravity"), "{all}");
        assert!(all.contains("claude mcp add ea") && all.contains("[mcp_servers.ea]"), "{all}");
    }

    let named = guides();
    let (code, with_guides, _) = run(&["mcp", "--guides", named.to_str().unwrap(), "--print-config", "json"]);
    assert_eq!(code, 0);
    let config: Value = serde_json::from_str(&with_guides).unwrap();
    let canonical = named.canonicalize().unwrap();
    assert_eq!(config["mcpServers"]["ea"]["args"], json!(["mcp", "--guides", canonical.to_str().unwrap()]));

    let (code, _, stderr) = run(&["mcp", "--print-config", "no-such-tool"]);
    assert_eq!(code, 2, "{stderr}");
}

// ---- the desk ----

#[test]
fn ea_desk_gives_the_agent_the_text_and_the_page_the_data() {
    let books = copy_of("books");
    with_desk(&books);
    let lines = [
        call(1, "ea_desk", json!({"case": "pump"})),
        call(2, "ea_desk", json!({})),
        call(3, "ea_show", json!({"case": "pump"})),
        call(4, "ea_desk", json!({"case": "no-such"})),
    ];
    let (_, messages, _) = session(&books.root, &["mcp"], &lines);
    for (id, args) in [(1, vec!["desk", "pump"]), (2, vec!["desk"])] {
        let (text, error) = tool_text(&messages, id);
        assert!(!error, "{text}");
        assert_eq!(text, ea(&books.root, &args).1);
        assert!(!text.contains("seal changed, floor wet"), "a row of the chart is in the text: {text}");
        let data = desk_data(&messages, id);
        let mut expected: Value = serde_json::from_str(&ea(&books.root, &[&args[..], &["--json"]].concat()).1).unwrap();
        expected["read_at"] = data["read_at"].clone();
        expected["lang"] = json!(null); // the server's to say, as `held` is
        assert_eq!(data, expected);
    }
    assert!(answer(&messages, 3)["result"].get("_meta").is_none());
    assert!(tool_text(&messages, 4).1);
    assert!(answer(&messages, 4)["result"].get("_meta").is_none());
}

/// In a terminal no page is shown, and an agent there sent the person to `ea desk` for the chart,
/// which prints text alone. The tool itself says where the chart is seen.
#[test]
fn ea_desk_tells_the_agent_where_the_chart_is_seen() {
    let books = copy_of("books");
    let (_, messages, _) = session(&books.root, &["mcp"], &[request(1, "tools/list", json!({}))]);
    let tools = answer(&messages, 1)["result"]["tools"].as_array().unwrap();
    let about = tools.iter().find(|tool| tool["name"] == "ea_desk").unwrap()["description"].as_str().unwrap();
    for said in [
        "The person sees no page and no chart unless you know that you run inside T3 Code or Claude Desktop",
        "never put a decision of the agent to them as a question",
        "give every point and its choices in words",
        "to see the chart, open the case in T3 Code or Claude Desktop",
        "`ea desk` on the command line prints this same text, with no chart",
    ] {
        assert!(about.contains(said), "{said:?} is not in: {about}");
    }
}

#[test]
fn the_page_of_the_desk_is_read_as_a_resource() {
    let books = copy_of("books");
    let lines = [request(1, "resources/read", json!({"uri": "ui://ea/desk"})), request(2, "resources/list", json!({}))];
    let (_, messages, _) = session(&books.root, &["mcp"], &lines);
    let contents = &answer(&messages, 1)["result"]["contents"];
    assert_eq!(contents.as_array().unwrap().len(), 1);
    assert_eq!((&contents[0]["uri"], &contents[0]["mimeType"]), (&json!("ui://ea/desk"), &json!("text/html;profile=mcp-app")));
    let page = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("desk/desk.html")).unwrap();
    assert_eq!(contents[0]["text"], page);
    assert!(!answer(&messages, 2)["result"].to_string().contains("ui://"), "the page is for its tool, and no guide");
}
