//! A session with `ea mcp`: the lines sent to it, and the messages it wrote.

use serde_json::{Value, json};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// A server started in `cwd` with `args` after `ea`, sent `lines` and then the end of its input.
/// Every line it wrote is parsed, and must be a JSON-RPC 2.0 message; the messages, its exit
/// code and its standard error come back.
pub fn session_in(program: &Path, cwd: &Path, args: &[&str], lines: &[String]) -> (i32, Vec<Value>, String) {
    let mut child = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .env_remove("EA_ROOT")
        .env_remove("EA_GUIDES_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let input: String = lines.iter().map(|line| format!("{line}\n")).collect();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(input.as_bytes());
    });
    let out = child.wait_with_output().unwrap();
    writer.join().unwrap();
    let stdout = String::from_utf8(out.stdout).expect("standard output is UTF-8");
    let messages = stdout
        .lines()
        .map(|line| {
            let message: Value = serde_json::from_str(line).unwrap_or_else(|e| panic!("not a JSON line ({e}): {line:?}"));
            assert_eq!(message["jsonrpc"], "2.0", "{line}");
            message
        })
        .collect();
    (out.status.code().unwrap_or(-1), messages, String::from_utf8_lossy(&out.stderr).into_owned())
}

pub fn session(cwd: &Path, args: &[&str], lines: &[String]) -> (i32, Vec<Value>, String) {
    session_in(Path::new(env!("CARGO_BIN_EXE_ea")), cwd, args, lines)
}

pub fn request(id: u64, method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

pub fn initialize(id: u64) -> String {
    request(id, "initialize", json!({"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "test", "version": "0"}}))
}

pub fn call(id: u64, tool: &str, arguments: Value) -> String {
    request(id, "tools/call", json!({"name": tool, "arguments": arguments}))
}

/// The answer to the request `id`, of which there must be one.
pub fn answer(messages: &[Value], id: u64) -> &Value {
    let found: Vec<&Value> = messages.iter().filter(|message| message["id"] == json!(id)).collect();
    assert_eq!(found.len(), 1, "one answer to {id}: {messages:#?}");
    found[0]
}

/// The text of a tool's result, and whether it is an error.
pub fn tool_text(messages: &[Value], id: u64) -> (String, bool) {
    let result = &answer(messages, id)["result"];
    let content = result["content"].as_array().unwrap_or_else(|| panic!("no content: {result}"));
    assert_eq!(content.len(), 1, "{result}");
    assert_eq!(content[0]["type"], "text", "{result}");
    (content[0]["text"].as_str().unwrap().to_string(), result["isError"].as_bool().expect("isError is a boolean"))
}

pub fn error_code(messages: &[Value], id: Value) -> i64 {
    let found: Vec<&Value> = messages.iter().filter(|message| message["id"] == id).collect();
    assert_eq!(found.len(), 1, "one answer to {id}: {messages:#?}");
    assert!(found[0].get("result").is_none(), "{}", found[0]);
    found[0]["error"]["code"].as_i64().unwrap_or_else(|| panic!("no error code: {}", found[0]))
}

/// The data that a result gives the page, taken out of its `_meta`.
pub fn desk_data(messages: &[Value], id: u64) -> Value {
    let result = &answer(messages, id)["result"];
    assert!(result.get("structuredContent").is_none(), "a host may give that to the agent in place of the text: {result}");
    result["_meta"]["ea/desk"].clone()
}
