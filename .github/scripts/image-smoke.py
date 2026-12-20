#!/usr/bin/env python3
"""Tests the container image of `ea mcp` against server.json, through Docker.

    python3 .github/scripts/image-smoke.py IMAGE SERVER_JSON WORKBENCH

The image must carry the server's name as its label, start `ea mcp` with no arguments given, answer
from the casebook inside it and from a folder mounted into it, and agree with SERVER_JSON on the
version. WORKBENCH is a casebook to copy and mount. The copy is made under the current folder, which
Docker must be able to mount.
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile

LABEL = "io.modelcontextprotocol.server.name"
CASE = "2026-11-23-metropt3-compressor"
MARKER = "Read from the mounted folder"
TOOLS = {
    "ea_check", "ea_methods", "ea_like", "ea_lessons", "ea_hypotheses", "ea_show", "ea_coverage", "ea_desk",
    "ea_list_guides", "ea_read_guide",
}
GUIDES = ["skill/equipment-analysis", "docs/workflow", "docs/five-questions", "docs/casebook", "rules/measuring"]


def check(ok, what):
    if not ok:
        sys.exit(f"image-smoke: {what}")


def docker(*args, text=None):
    done = subprocess.run(["docker", *args], input=text, capture_output=True, encoding="utf-8", timeout=600)
    check(done.returncode == 0, f"docker {args[0]} failed: {done.stderr.strip()}")
    return done.stdout


def ask(run_options, image, requests, server_options=()):
    """Starts the server in the image, sends the requests, and returns the results in their order."""
    hello = {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "0"}}
    messages = [("initialize", hello), *requests]
    lines = "".join(json.dumps({"jsonrpc": "2.0", "id": n, "method": m, "params": p}) + "\n" for n, (m, p) in enumerate(messages))
    out = docker("run", "-i", "--rm", "--network", "none", *run_options, image, *server_options, text=lines)
    answers = {answer["id"]: answer for answer in map(json.loads, out.splitlines())}
    check(sorted(answers) == list(range(len(messages))), f"not one answer to each request: {sorted(answers)}")
    for answer in answers.values():
        check("result" in answer, f"an error answer: {answer.get('error')}")
    return [answers[n]["result"] for n in range(len(messages))]


def call(name, **arguments):
    return ("tools/call", {"name": name, "arguments": arguments})


def said(result):
    text = "".join(part.get("text", "") for part in result["content"])
    check(not result.get("isError"), f"a tool failed: {text}")
    return text


def main():
    if len(sys.argv) != 4:
        sys.exit("usage: image-smoke.py IMAGE SERVER_JSON WORKBENCH")
    image, server_json, workbench = sys.argv[1:]
    with open(server_json, encoding="utf-8") as handle:
        server = json.load(handle)
    package = server["packages"][0]
    version = server["version"]
    check(len(server["description"]) <= 100, "the description in server.json is over 100 characters")
    check(package["identifier"].endswith(f":{version}"), "the image tag in server.json is not its version")

    labels = json.loads(docker("image", "inspect", "--format", "{{json .Config.Labels}}", image)) or {}
    check(labels.get(LABEL) == server["name"], f"the label {LABEL} is {labels.get(LABEL)!r}, not {server['name']!r}")

    hello, listed, books, guides = ask([], image, [("tools/list", {}), call("ea_check"), call("ea_list_guides")])
    check(hello["serverInfo"]["version"] == version, f"the image holds ea {hello['serverInfo']['version']}, server.json says {version}")
    names = {tool["name"] for tool in listed["tools"]}
    check(names == TOOLS, f"the tools are {sorted(names)}")
    check("books ok" in said(books), f"the casebook inside: {said(books)}")
    for guide in GUIDES:
        check(guide in said(guides), f"no guide {guide}")

    # A user's own folder, told apart from the casebook inside by one changed title.
    with tempfile.TemporaryDirectory(dir=os.getcwd()) as scratch:
        own = os.path.join(scratch, "books")
        shutil.copytree(workbench, own)
        case_file = os.path.join(own, "cases", CASE, "case.json")
        with open(case_file, encoding="utf-8") as handle:
            case = json.load(handle)
        case["title"] = MARKER
        with open(case_file, "w", encoding="utf-8") as handle:
            json.dump(case, handle)
        mount = ["-v", f"{own}:/data:ro"]
        _, shown = ask(mount, image, [call("ea_show", case=CASE, root="/data")])
        check(MARKER in said(shown), "a call with root=/data did not read the mounted folder")
        _, shown = ask(mount, image, [call("ea_show", case=CASE)], ["--root", "/data"])
        check(MARKER in said(shown), "a server started with --root /data did not read the mounted folder")

    # The desk's demo: without --decide nothing writes; with it, the page's tools and the agent's are there.
    demo = ["--root", "/app/desk-demo"]
    _, listed, desk = ask([], image, [("tools/list", {}), call("ea_desk")], demo)
    check({tool["name"] for tool in listed["tools"]} == TOOLS, "a server without --decide offers a tool that writes")
    check("decided by the agent: 2" in said(desk), f"the desk's demo: {said(desk)}")
    _, listed = ask([], image, [("tools/list", {})], [*demo, "--decide"])
    extra = {tool["name"] for tool in listed["tools"]} - TOOLS
    check(extra == {"ea_decide", "ea_hold", "save_answers"}, f"--decide adds {sorted(extra)}")

    print(f"image-smoke: ok ({image}, ea {version})")


if __name__ == "__main__":
    main()
