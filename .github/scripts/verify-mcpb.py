#!/usr/bin/env python3
"""Check a built Claude Desktop extension (.mcpb) on macOS or Windows before publishing.

Usage: python3 -I .github/scripts/verify-mcpb.py FILE [--sha256 HEX | --sha256sums FILE]

Unpacks FILE into a scratch folder and runs eight checks, in order. Prints `ok: <check>` for each
one that passes and exits 0; at the first that fails it prints `FAIL: <check>: <why>` and exits 1.
Exit 2 on a usage error.

  layout               safe unpack, required files, and binaries for every declared platform
  manifest             @anthropic-ai/mcpb validate passes on manifest.json
  read-only            the manifest never passes --decide
  fresh home           the program starts as the manifest says for this OS, in an empty home,
                       answers initialize and tools/list, and exposes only read-only tools
  answers              ea_check, ea_desk, ea_like (leaking compressor) and ea_list_guides answer
  workbench unchanged  nothing was written into the bundled workbench
  no network           on macOS, all of the above again under sandbox-exec denying network*
  checksum             FILE matches --sha256, --sha256sums, or FILE.sha256 beside it
"""
import argparse
import hashlib
import json
import os
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import threading
import zipfile
from pathlib import Path

MCPB = "@anthropic-ai/mcpb@2.1.2"
NO_NETWORK = "(version 1)(allow default)(deny network* (with send-signal SIGKILL))"
TIMEOUT = 30
REQUIRED_FILES = [
    "manifest.json",
    "LICENSE",
    "CONTENT-LICENSE.md",
    "THIRD-PARTY-LICENSES.md",
    "workbench/ontology.json",
    "skills/equipment-analysis/SKILL.md",
    "docs/workflow.md",
]
REQUIRED_TOOLS = {
    "ea_check", "ea_methods", "ea_like", "ea_lessons", "ea_hypotheses",
    "ea_show", "ea_desk", "ea_coverage", "ea_list_guides", "ea_read_guide",
}
FORBIDDEN_TOOLS = {"ea_decide", "ea_hold", "save_answers"}
REQUIRED_GUIDES = [
    "skill/equipment-analysis",
    "docs/workflow",
    "docs/five-questions",
    "docs/casebook",
    "rules/measuring",
]
MACHO_MAGICS = (b"\xcf\xfa\xed\xfe", b"\xfe\xed\xfa\xcf", b"\xca\xfe\xba\xbe")


class CheckFailed(Exception):
    def __init__(self, check, why):
        super().__init__(f"{check}: {why}")
        self.check, self.why = check, why


def unpack(file, out):
    """Unpacks the extension (a zip) into `out`. Refuses traversal, absolute paths, and symlinks."""
    out = Path(out)
    with zipfile.ZipFile(file) as z:
        for info in z.infolist():
            name = Path(info.filename)
            mode = info.external_attr >> 16
            if (
                name.is_absolute()
                or info.filename.startswith(("/", "\\"))
                or bool(name.drive)
                or ".." in name.parts
                or (mode & 0o170000) == 0o120000
            ):
                raise CheckFailed("unpack", f"unsafe entry: {info.filename}")
        for info in z.infolist():
            path = Path(z.extract(info, out))
            mode = (info.external_attr >> 16) & 0o777
            if mode and path.is_file() and sys.platform != "win32":
                path.chmod(mode)


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def _parse_sums(path):
    sums = {}
    for raw in Path(path).read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        m = re.match(r"^([0-9a-fA-F]{64})\s+\*?(.+)$", line)
        if m:
            name = m.group(2).strip()
            if name.startswith("./"):
                name = name[2:]
            sums[Path(name).name] = m.group(1).lower()
    return sums


def check_checksum(file, given, sums_file):
    """Compares `file` with `given`, else `sums_file`, else `file.sha256`. Returns 'ok' or 'skip'."""
    file = Path(file)
    recorded = Path(f"{file}.sha256")
    if given:
        expected, source = given.strip().lower(), "--sha256"
    elif sums_file:
        sums = _parse_sums(sums_file)
        if file.name not in sums:
            raise CheckFailed("checksum", f"{sums_file} has no line for {file.name}")
        expected, source = sums[file.name], str(sums_file)
    elif recorded.is_file():
        expected, source = recorded.read_text(encoding="utf-8").split()[0].lower(), recorded.name
    else:
        return "skip"
    actual = sha256(file)
    if expected != actual:
        raise CheckFailed("checksum", f"{source} says {expected}, the file is {actual}")
    return "ok"


def tree_hashes(folder):
    return {str(p.relative_to(folder)): sha256(p) for p in sorted(Path(folder).rglob("*")) if p.is_file()}


def resolve_command(manifest, unpacked, platform_name):
    """Resolves command + args from `manifest.server.mcp_config` for `platform_name`."""
    cfg = manifest["server"]["mcp_config"]
    override = (cfg.get("platform_overrides") or {}).get(platform_name) or {}
    command = override.get("command", cfg["command"])
    args = override.get("args", cfg.get("args", []))
    fill = lambda s: s.replace("${__dirname}", str(unpacked))
    return [fill(command), *[fill(a) for a in args]]


def check_readonly_config(manifest):
    cfg = manifest["server"]["mcp_config"]
    candidates = [cfg.get("args", [])]
    for ov in (cfg.get("platform_overrides") or {}).values():
        candidates.append(ov.get("args", []))
    for args in candidates:
        if "--decide" in args:
            raise CheckFailed("read-only", "manifest mcp_config passes --decide")


def check_layout(unpacked, manifest):
    for rel in REQUIRED_FILES:
        if not (unpacked / rel).is_file():
            raise CheckFailed("layout", f"missing required file: {rel}")
    platforms = (manifest.get("compatibility") or {}).get("platforms") or []
    if not platforms:
        raise CheckFailed("layout", "manifest compatibility.platforms is empty")
    if "darwin" in platforms:
        ea_mac = unpacked / "server" / "ea"
        if not ea_mac.is_file():
            raise CheckFailed("layout", "darwin declared, but server/ea is missing")
        if not any(ea_mac.read_bytes().startswith(m) for m in MACHO_MAGICS):
            raise CheckFailed("layout", "server/ea is not a Mach-O binary")
        if sys.platform != "win32" and not (stat.S_IMODE(ea_mac.stat().st_mode) & 0o111):
            raise CheckFailed("layout", "server/ea is not executable")
    if "win32" in platforms:
        ea_win = unpacked / "server" / "ea.exe"
        if not ea_win.is_file():
            raise CheckFailed("layout", "win32 declared, but server/ea.exe is missing")
        if not ea_win.read_bytes().startswith(b"MZ"):
            raise CheckFailed("layout", "server/ea.exe is not a Windows PE binary")


class Server:
    """Runs the bundled `ea mcp` as the manifest says for this platform, in an empty home."""

    def __init__(self, manifest, unpacked, home, closed_network):
        command = resolve_command(manifest, unpacked, sys.platform)
        if closed_network:
            command = ["/usr/bin/sandbox-exec", "-p", NO_NETWORK, *command]
        self.stderr = tempfile.TemporaryFile()
        env = {"HOME": str(home), "USERPROFILE": str(home), "PATH": os.environ.get("PATH", "/usr/bin:/bin")}
        if sys.platform == "win32":
            for k in ("SYSTEMROOT", "WINDIR", "COMSPEC", "TEMP", "TMP"):
                if k in os.environ:
                    env[k] = os.environ[k]
        self.proc = subprocess.Popen(
            command,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=self.stderr,
            env=env,
        )
        self.next_id = 0

    def said(self):
        self.stderr.seek(0)
        return self.stderr.read().decode("utf-8", "replace").strip()

    def send(self, message):
        self.proc.stdin.write((json.dumps(message) + "\n").encode("utf-8"))
        self.proc.stdin.flush()

    def _readline_timeout(self):
        box = []
        def reader():
            box.append(self.proc.stdout.readline())
        t = threading.Thread(target=reader, daemon=True)
        t.start()
        t.join(TIMEOUT)
        if t.is_alive():
            return None
        return box[0] if box else b""

    def request(self, check, method, params):
        self.next_id += 1
        try:
            self.send({"jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params})
            line = self._readline_timeout()
        except OSError as e:
            raise CheckFailed(check, f"the program stopped ({e}): {self.said()}")
        if line is None:
            raise CheckFailed(check, f"timed out waiting for {method}: {self.said() or 'nothing on stderr'}")
        if not line:
            raise CheckFailed(check, f"no answer to {method}: {self.said() or 'nothing on stderr'}")
        reply = json.loads(line.decode("utf-8"))
        if reply.get("id") != self.next_id or "result" not in reply:
            raise CheckFailed(check, f"{method} answered {line.decode('utf-8', 'replace').strip()[:300]}")
        return reply["result"]

    def tool(self, check, name, arguments):
        result = self.request(check, "tools/call", {"name": name, "arguments": arguments})
        text = "".join(part.get("text", "") for part in result.get("content", []))
        if result.get("isError"):
            raise CheckFailed(check, f"{name}: {text}")
        return text

    def close(self):
        try:
            self.proc.stdin.close()
            self.proc.wait(timeout=TIMEOUT)
        except (OSError, subprocess.TimeoutExpired):
            self.proc.kill()
        self.stderr.close()


def session(manifest, unpacked, scratch, closed_network, passed):
    home = Path(tempfile.mkdtemp(dir=scratch, prefix="home-"))
    server = Server(manifest, unpacked, home, closed_network)
    answers = {}
    try:
        check = "fresh home"
        init = server.request(check, "initialize", {
            "protocolVersion": "2025-03-26", "capabilities": {},
            "clientInfo": {"name": "verify-mcpb", "version": "0"},
        })
        server.send({"jsonrpc": "2.0", "method": "notifications/initialized", "params": {}})
        info = init.get("serverInfo") or {}
        if info.get("version") != manifest.get("version"):
            raise CheckFailed(check, f"server version {info.get('version')!r} != manifest {manifest.get('version')!r}")

        tools = server.request(check, "tools/list", {})["tools"]
        names = [t["name"] for t in tools]
        forbidden = sorted(set(names) & FORBIDDEN_TOOLS)
        if forbidden:
            raise CheckFailed(check, f"server exposed writing tool(s): {', '.join(forbidden)}")
        if set(names) != REQUIRED_TOOLS:
            raise CheckFailed(check, f"unexpected tools: {sorted(names)}")
        for t in tools:
            marks = t.get("annotations") or {}
            if marks.get("readOnlyHint") is not True or marks.get("destructiveHint") is not False:
                raise CheckFailed(check, f"{t['name']} is not marked read-only: {marks}")
        manifest_names = [t["name"] for t in manifest.get("tools", [])]
        if manifest_names != names:
            raise CheckFailed(check, f"manifest tools {manifest_names} != server tools {names}")
        answers["server"] = info
        answers["tools"] = names
        passed(check)

        check = "answers"
        checked = server.tool(check, "ea_check", {})
        if "books ok" not in checked:
            raise CheckFailed(check, f"ea_check: {checked.strip()}")
        desk = server.tool(check, "ea_desk", {})
        if "only you can answer: 1" not in desk:
            raise CheckFailed(check, f"ea_desk did not report the open case question: {desk.strip()[:200]}")
        like = server.tool(check, "ea_like", {"machine": "air-compressor", "fails": "leak"})
        if "2026-11-23-metropt3-compressor" not in like:
            raise CheckFailed(check, f"ea_like missed the compressor leak case: {like.strip()[:200]}")
        guides = server.tool(check, "ea_list_guides", {})
        for g in REQUIRED_GUIDES:
            if g not in guides:
                raise CheckFailed(check, f"ea_list_guides missed {g}")
        answers["ea_check"] = checked
        answers["ea_desk"] = desk
        answers["ea_like"] = like
        answers["ea_list_guides"] = guides
        passed(check)
        return answers
    finally:
        server.close()


def verify(file, scratch, say, given_sha256=None, sums_file=None):
    unpacked = scratch / "unpacked"
    unpack(file, unpacked)
    manifest_path = unpacked / "manifest.json"
    if not manifest_path.is_file():
        raise CheckFailed("layout", "the file holds no manifest.json")
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    check_layout(unpacked, manifest)
    say("layout")

    npx = shutil.which("npx")
    if not npx:
        raise CheckFailed("manifest", "npx is not on PATH (Node.js is required to run mcpb validate)")
    done = subprocess.run([npx, "-y", MCPB, "validate", str(manifest_path)],
                          capture_output=True, text=True, timeout=300)
    if done.returncode != 0:
        raise CheckFailed("manifest", (done.stdout + done.stderr).strip())
    say("manifest")

    check_readonly_config(manifest)
    say("read-only")

    platforms = (manifest.get("compatibility") or {}).get("platforms") or []
    if sys.platform not in platforms:
        raise CheckFailed("fresh home", f"this platform ({sys.platform}) is not in manifest platforms {platforms}")

    wb_before = tree_hashes(unpacked / "workbench")
    answers = session(manifest, unpacked, scratch, False, say)

    if tree_hashes(unpacked / "workbench") != wb_before:
        raise CheckFailed("workbench unchanged", "a file under workbench/ changed, came or went")
    say("workbench unchanged")

    if Path("/usr/bin/sandbox-exec").exists():
        try:
            again = session(manifest, unpacked, scratch, True, lambda check: None)
        except CheckFailed as e:
            raise CheckFailed("no network", f"{e.check}: {e.why}")
        if again != answers:
            raise CheckFailed("no network", "the answers differ from the run with the network open")
        if tree_hashes(unpacked / "workbench") != wb_before:
            raise CheckFailed("no network", "a file under workbench/ changed, came or went")
        say("no network")
    else:
        print("skip: no network: sandbox-exec is macOS only", flush=True)

    if check_checksum(file, given_sha256, sums_file) == "ok":
        say("checksum")
    else:
        print(f"skip: checksum: no {file.name}.sha256 beside the file and no --sha256/--sha256sums given", flush=True)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("file", metavar="FILE")
    ap.add_argument("--sha256", metavar="HEX", help="the expected SHA-256 of FILE")
    ap.add_argument("--sha256sums", metavar="SUMS", help="SHA256SUMS file containing FILE")
    a = ap.parse_args()
    if a.sha256 and a.sha256sums:
        print("give --sha256 or --sha256sums, not both", file=sys.stderr)
        return 2
    file = Path(a.file).resolve()
    if not file.is_file():
        print(f"{a.file} is not a file", file=sys.stderr)
        return 2
    with tempfile.TemporaryDirectory(prefix="verify-mcpb-") as scratch:
        try:
            verify(file, Path(scratch), lambda check: print(f"ok: {check}", flush=True), a.sha256, a.sha256sums)
        except CheckFailed as e:
            print(f"FAIL: {e.check}: {e.why}")
            return 1
        except (zipfile.BadZipFile, subprocess.TimeoutExpired, json.JSONDecodeError, KeyError) as e:
            print(f"FAIL: {type(e).__name__}: {e}")
            return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
