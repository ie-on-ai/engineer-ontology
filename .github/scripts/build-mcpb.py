#!/usr/bin/env python3
"""Build the Claude Desktop extension (.mcpb) for macOS (Apple silicon) and Windows (x86_64).

Usage:
  python3 -I .github/scripts/build-mcpb.py \\
    [--darwin-bin PATH | --darwin-archive PATH] \\
    [--windows-bin PATH | --windows-archive PATH] \\
    [--sha256sums FILE] [--darwin-sha256 HEX] [--windows-sha256 HEX] \\
    [--host-ea PATH] [--darwin-only] [--out-dir DIR] [--out FILE] \\
    [--homepage URL] [--desktop-floor VERSION]

By default builds one cross-platform bundle holding both `server/ea` (macOS Apple silicon) and
`server/ea.exe` (Windows x86_64), plus the committed public workbench, guides, and licence notices,
running `ea mcp --root ${__dirname}/workbench --guides ${__dirname}` without `--decide` (read-only).

For a release bundle on a Mac, pass `--windows-archive` with `--sha256sums` (or `--windows-sha256`);
the Mac program is built locally unless `--darwin-bin` or `--darwin-archive` is given. In CI on
Linux, pass both `--darwin-archive` and `--windows-archive` with their checksums plus `--host-ea`
so the script can ask `ea mcp` for its read-only tool list.

Pass `--darwin-only` for a local macOS-only bundle (`engineer-ontology-v<version>-darwin.mcpb`)
when testing on a Mac before a Windows archive is built.

Exit 0 on success; 2 on a usage error; 1 when a step fails.
"""
import argparse
import hashlib
import io
import json
import os
import re
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
DARWIN_TARGET = "aarch64-apple-darwin"
WINDOWS_TARGET = "x86_64-pc-windows-msvc"
MCPB = "@anthropic-ai/mcpb@2.1.2"
# The author's name forms the extension's id in Claude Desktop
# (local.mcpb.<author>.<name>). Never change it after the first release: users
# would get a second extension beside the first.
AUTHOR = "IE on AI"
NAME = "engineer-ontology"
DISPLAY_NAME = "Engineer Ontology"
REPOSITORY = "https://github.com/ie-on-ai/engineer-ontology"
DESCRIPTION = (
    "Read-only equipment-analysis casebook (20 closed cases, 40 methods, 44 rules) "
    "and shop-floor guides for Claude Desktop."
)
COMMITTED = ["LICENSE", "CONTENT-LICENSE.md", "docs/workflow.md", "skills", "workbench"]
FORBIDDEN_TOOLS = {"ea_decide", "ea_hold", "save_answers"}
REQUIRED_TOOLS = {
    "ea_check", "ea_methods", "ea_like", "ea_lessons", "ea_hypotheses",
    "ea_show", "ea_desk", "ea_coverage", "ea_list_guides", "ea_read_guide",
}
MACHO_MAGICS = (b"\xcf\xfa\xed\xfe", b"\xfe\xed\xfa\xcf", b"\xca\xfe\xba\xbe")
VCRUNTIME_RE = re.compile(rb"vcruntime140|api-ms-win-crt-", re.IGNORECASE)


class Failed(Exception):
    """A step failed: `code` is the exit code, the message goes to stderr."""

    def __init__(self, message, code=1):
        super().__init__(message)
        self.code = code


def cargo_version(cargo_toml):
    """The package version in `cargo_toml`."""
    with open(cargo_toml, "rb") as f:
        return tomllib.load(f)["package"]["version"]


def manifest(version, platforms, tools, desktop_floor, homepage):
    """The extension's manifest.json (MCPB manifest_version 0.3)."""
    args = ["mcp", "--root", "${__dirname}/workbench", "--guides", "${__dirname}"]
    mcp_config = {
        "command": "${__dirname}/server/ea",
        "args": args,
    }
    if "win32" in platforms:
        mcp_config["platform_overrides"] = {
            "darwin": {"command": "${__dirname}/server/ea", "args": args},
            "win32": {"command": "${__dirname}/server/ea.exe", "args": args},
        }
    compatibility = {"platforms": list(platforms)}
    if desktop_floor:
        compatibility["claude_desktop"] = f">={desktop_floor}"
    return {
        "manifest_version": "0.3",
        "name": NAME,
        "display_name": DISPLAY_NAME,
        "version": version,
        "description": DESCRIPTION,
        "author": {"name": AUTHOR},
        "homepage": homepage,
        "repository": {"type": "git", "url": REPOSITORY},
        "license": "MIT",
        "server": {
            "type": "binary",
            "entry_point": "server/ea",
            "mcp_config": mcp_config,
        },
        "tools": [{"name": t["name"], "description": t["description"]} for t in tools],
        "compatibility": compatibility,
    }


def run(cmd, what, **kwargs):
    """Runs `cmd`; a failure names the step, with what the command wrote."""
    done = subprocess.run(cmd, capture_output=True, text=True, **kwargs)
    if done.returncode != 0:
        raise Failed(f"{what} failed ({done.returncode}):\n{done.stdout}{done.stderr}".rstrip())
    return done.stdout


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def parse_sha256sums(path):
    """Maps archive basename to lowercase hex SHA-256 from a SHA256SUMS file."""
    sums = {}
    for lineno, raw in enumerate(Path(path).read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        if not line:
            continue
        m = re.match(r"^([0-9a-fA-F]{64})\s+\*?(.+)$", line)
        if not m:
            raise Failed(f"{path}:{lineno}: not `<sha256>  <file>`", code=2)
        name = m.group(2).strip()
        if name.startswith("./"):
            name = name[2:]
        sums[Path(name).name] = m.group(1).lower()
    return sums


def expected_checksum(archive, given_hex, sums_file):
    """Finds the expected SHA-256 for `archive`, or fails with exit 2 when none is provided."""
    archive = Path(archive)
    if given_hex:
        digest = given_hex.strip().lower()
        if not re.fullmatch(r"[0-9a-f]{64}", digest):
            raise Failed(f"not a 64-character hex SHA-256: {given_hex!r}", code=2)
        return digest, "given checksum"
    if sums_file:
        sums = parse_sha256sums(sums_file)
        if archive.name not in sums:
            raise Failed(f"{sums_file} has no line for {archive.name}", code=2)
        return sums[archive.name], str(sums_file)
    sidecar = Path(f"{archive}.sha256")
    if sidecar.is_file():
        sums = parse_sha256sums(sidecar)
        if archive.name in sums:
            return sums[archive.name], sidecar.name
        first = sidecar.read_text(encoding="utf-8").split()[0].lower()
        if re.fullmatch(r"[0-9a-f]{64}", first):
            return first, sidecar.name
    raise Failed(
        f"{archive.name}: no checksum to verify against; pass --sha256sums or --darwin-sha256/--windows-sha256",
        code=2,
    )


def verify_archive_checksum(archive, given_hex, sums_file):
    expected, source = expected_checksum(archive, given_hex, sums_file)
    actual = sha256(archive)
    if actual != expected:
        raise Failed(f"SHA-256 mismatch for {Path(archive).name} ({source}): expected {expected}, got {actual}")
    return actual


def _safe_relpath(name):
    p = Path(name)
    if p.is_absolute() or name.startswith(("/", "\\")) or bool(p.drive) or ".." in p.parts:
        raise Failed(f"unsafe entry in archive: {name}")
    return p


def extract_from_archive(archive, bin_name, dest, expected_sha256=None, sums_file=None, notices_out=None):
    """Verifies `archive`'s SHA-256 and safely extracts `bin_name` (and optionally
    THIRD-PARTY-LICENSES.md) without following symlinks or writing outside `dest`."""
    archive = Path(archive)
    if not archive.is_file():
        raise Failed(f"{archive} is not a file", code=2)
    verify_archive_checksum(archive, expected_sha256, sums_file)
    dest = Path(dest)
    dest.parent.mkdir(parents=True, exist_ok=True)
    found_bin = []
    found_notices = None

    if archive.name.endswith(".zip"):
        with zipfile.ZipFile(archive) as z:
            for info in z.infolist():
                rel = _safe_relpath(info.filename)
                mode = info.external_attr >> 16
                if (mode & 0o170000) == 0o120000:
                    raise Failed(f"unsafe symlink entry in archive: {info.filename}")
                if info.is_dir():
                    continue
                if rel.name == bin_name:
                    found_bin.append(info)
                elif notices_out is not None and rel.name == "THIRD-PARTY-LICENSES.md" and found_notices is None:
                    found_notices = z.read(info)
            if len(found_bin) != 1:
                raise Failed(f"{archive.name}: expected 1 {bin_name}, found {len(found_bin)}")
            dest.write_bytes(z.read(found_bin[0]))
    elif archive.name.endswith((".tar.gz", ".tgz")):
        with tarfile.open(archive, "r:gz") as t:
            members = t.getmembers()
            for member in members:
                rel = _safe_relpath(member.name)
                if member.issym() or member.islnk():
                    raise Failed(f"unsafe link entry in archive: {member.name}")
                if not member.isfile():
                    continue
                if rel.name == bin_name:
                    found_bin.append(member)
                elif notices_out is not None and rel.name == "THIRD-PARTY-LICENSES.md" and found_notices is None:
                    found_notices = t.extractfile(member).read()
            if len(found_bin) != 1:
                raise Failed(f"{archive.name}: expected 1 {bin_name}, found {len(found_bin)}")
            dest.write_bytes(t.extractfile(found_bin[0]).read())
    else:
        raise Failed(f"{archive.name}: unsupported archive format (expected .tar.gz or .zip)", code=2)

    if not bin_name.endswith(".exe"):
        dest.chmod(0o755)
    if notices_out is not None and found_notices is not None:
        Path(notices_out).write_bytes(found_notices)


def builder_folders(home, root, env):
    """(folder, mapped) prefixes that the Rust compiler may embed into the binary."""
    folders = [(Path(home), "/home")]
    for name, mapped in (("CARGO_HOME", "/cargo"), ("RUSTUP_HOME", "/rustup")):
        if env.get(name):
            folders.append((Path(env[name]), mapped))
    return [*folders, (Path(root), f"/{NAME}")]


def rustflags(home, root, given, env=None):
    remap = [f"--remap-path-prefix={folder}={mapped}" for folder, mapped in builder_folders(home, root, env or {})]
    return " ".join([given, *remap]).strip()


def check_no_private_path(program, folders):
    data = Path(program).read_bytes()
    count = sum(data.count(str(folder).encode()) for folder in folders)
    if count:
        raise Failed(f"the program holds a folder of this computer {count} time(s); it was not packed")


def check_darwin_binary(program):
    data = Path(program).read_bytes()
    if not any(data.startswith(magic) for magic in MACHO_MAGICS):
        raise Failed(f"{program}: not a macOS Mach-O binary")
    if sys.platform == "darwin":
        archs = run(["lipo", "-archs", str(program)], "lipo").strip()
        if archs != "arm64":
            raise Failed(f"{program}: built for `{archs}`, not arm64")
        otool = run(["otool", "-l", str(program)], "otool")
        if "minos 11.0" not in otool:
            raise Failed(f"{program}: MACOSX_DEPLOYMENT_TARGET is not 11.0")
        return archs
    return "arm64 (unverified on non-macOS host)"


def check_windows_binary(program):
    data = Path(program).read_bytes()
    if not data.startswith(b"MZ"):
        raise Failed(f"{program}: not a Windows PE binary")
    if VCRUNTIME_RE.search(data):
        raise Failed(f"{program}: depends on the Visual C++ runtime (build with +crt-static)")


def build_darwin_program(stage):
    """Builds `ea` locally for macOS Apple silicon with private paths remapped."""
    if sys.platform != "darwin":
        raise Failed("cannot build the macOS binary on a non-macOS host; pass --darwin-archive or --darwin-bin", code=2)
    env = dict(os.environ)
    env["MACOSX_DEPLOYMENT_TARGET"] = "11.0"
    env["RUSTFLAGS"] = rustflags(Path.home(), ROOT, env.get("RUSTFLAGS", ""), env)
    run(["cargo", "build", "--release", "--locked", "--target", DARWIN_TARGET, "-p", "ea"],
        "cargo build", cwd=ROOT, env=env)
    program = stage / "server" / "ea"
    program.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(ROOT / "target" / DARWIN_TARGET / "release" / "ea", program)
    program.chmod(0o755)
    check_no_private_path(program, [folder for folder, _ in builder_folders(Path.home(), ROOT, env)])
    archs = check_darwin_binary(program)
    return program, archs


def copy_committed_files(root, stage):
    """Copies LICENSE, CONTENT-LICENSE.md, docs/workflow.md, skills/ and workbench/ as committed at HEAD."""
    raw = subprocess.run(
        ["git", "archive", "--format=tar", "HEAD", *COMMITTED],
        cwd=root, check=True, capture_output=True,
    ).stdout
    with tarfile.open(fileobj=io.BytesIO(raw)) as archive:
        for member in archive.getmembers():
            rel = _safe_relpath(member.name)
            if member.issym() or member.islnk():
                raise Failed(f"refusing to bundle symlink from git archive: {member.name}")
            if not member.isfile():
                continue
            dest = stage / rel
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(archive.extractfile(member).read())
            dest.chmod(stat.S_IMODE(member.mode) & 0o777)


def generate_third_party_notices(root, out):
    script = Path(root) / ".github" / "scripts" / "third-party-licenses.py"
    run([sys.executable, str(script), DARWIN_TARGET, str(out)], "third-party notices", cwd=root)


def check_readonly_tools(tools):
    names = [t["name"] for t in tools]
    forbidden = sorted(set(names) & FORBIDDEN_TOOLS)
    if forbidden:
        raise Failed(f"bundle server must be read-only, but exposed writing tool(s): {', '.join(forbidden)}")
    missing = sorted(REQUIRED_TOOLS - set(names))
    if missing:
        raise Failed(f"bundle server is missing required tool(s): {', '.join(missing)}")
    for t in tools:
        ann = t.get("annotations") or {}
        if ann.get("readOnlyHint") is not True or ann.get("destructiveHint") is not False:
            raise Failed(f"tool {t['name']} is not marked read-only (annotations: {ann})")


def server_tools(program, stage):
    """Asks `program mcp --root <stage>/workbench --guides <stage>` for its read-only tool list."""
    lines = [
        {"jsonrpc": "2.0", "id": 1, "method": "initialize",
         "params": {"protocolVersion": "2025-03-26", "capabilities": {},
                    "clientInfo": {"name": "build-mcpb", "version": "0"}}},
        {"jsonrpc": "2.0", "method": "notifications/initialized", "params": {}},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}},
    ]
    with tempfile.TemporaryDirectory() as home:
        env = {"HOME": home, "USERPROFILE": home, "PATH": os.environ.get("PATH", "/usr/bin:/bin")}
        out = run(
            [str(program), "mcp", "--root", str(stage / "workbench"), "--guides", str(stage)],
            "ea mcp",
            input="".join(json.dumps(line) + "\n" for line in lines),
            env=env,
            timeout=30,
        )
    for line in out.splitlines():
        reply = json.loads(line)
        if reply.get("id") == 2 and "result" in reply:
            tools = reply["result"]["tools"]
            check_readonly_tools(tools)
            return [{"name": t["name"], "description": t["description"]} for t in tools]
    raise Failed(f"ea mcp listed no tools:\n{out}".rstrip())


def npx_command():
    npx = shutil.which("npx")
    if not npx:
        raise Failed("npx is not on PATH (Node.js is required to pack .mcpb)", code=2)
    return npx


def build(args):
    platforms = ["darwin"] if args.darwin_only else ["darwin", "win32"]
    if "darwin" in platforms and sys.platform == "win32":
        raise Failed(
            "cannot pack a bundle containing macOS binaries on Windows: mcpb pack on Windows drops Unix execute bits",
            code=2,
        )

    version = cargo_version(ROOT / "ea" / "Cargo.toml")
    out_dir = Path(args.out_dir).resolve() if args.out_dir else (ROOT / "target" / "mcpb")
    stage = out_dir / "stage"
    if stage.exists():
        shutil.rmtree(stage)
    stage.mkdir(parents=True)

    notices_path = stage / "THIRD-PARTY-LICENSES.md"
    server_dir = stage / "server"
    server_dir.mkdir(parents=True)

    # 1. macOS binary
    darwin_prog = server_dir / "ea"
    if args.darwin_archive:
        extract_from_archive(
            args.darwin_archive, "ea", darwin_prog,
            expected_sha256=args.darwin_sha256, sums_file=args.sha256sums,
            notices_out=notices_path,
        )
        archs = check_darwin_binary(darwin_prog)
        darwin_src = f"archive {Path(args.darwin_archive).name}"
    elif args.darwin_bin:
        shutil.copy2(args.darwin_bin, darwin_prog)
        darwin_prog.chmod(0o755)
        archs = check_darwin_binary(darwin_prog)
        darwin_src = f"binary {args.darwin_bin}"
    else:
        darwin_prog, archs = build_darwin_program(stage)
        darwin_src = "local cargo build"

    # 2. Windows binary (unless --darwin-only)
    windows_src = "omitted (--darwin-only)"
    if "win32" in platforms:
        windows_prog = server_dir / "ea.exe"
        if args.windows_archive:
            extract_from_archive(
                args.windows_archive, "ea.exe", windows_prog,
                expected_sha256=args.windows_sha256, sums_file=args.sha256sums,
                notices_out=None if notices_path.is_file() else notices_path,
            )
            check_windows_binary(windows_prog)
            windows_src = f"archive {Path(args.windows_archive).name}"
        else:
            shutil.copy2(args.windows_bin, windows_prog)
            check_windows_binary(windows_prog)
            windows_src = f"binary {args.windows_bin}"

    # 3. Committed workbench, guides, licences, and third-party notices
    copy_committed_files(ROOT, stage)
    if not notices_path.is_file():
        generate_third_party_notices(ROOT, notices_path)

    # 4. Ask an executable `ea` on this host for the read-only tool list
    if args.host_ea:
        host_ea = Path(args.host_ea)
    elif sys.platform == "darwin":
        host_ea = darwin_prog
    else:
        raise Failed("on a non-macOS host, pass --host-ea PATH (a runnable `ea` for this OS) to query tools/list", code=2)
    tools = server_tools(host_ea, stage)

    # 5. Write manifest.json, validate and pack
    manifest_data = manifest(version, platforms, tools, args.desktop_floor, args.homepage)
    (stage / "manifest.json").write_text(
        json.dumps(manifest_data, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )

    default_name = f"{NAME}-v{version}-darwin.mcpb" if args.darwin_only else f"{NAME}-v{version}.mcpb"
    out = Path(args.out).resolve() if args.out else (out_dir / default_name)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.unlink(missing_ok=True)

    npx = npx_command()
    run([npx, "-y", MCPB, "validate", str(stage / "manifest.json")], "mcpb validate")
    run([npx, "-y", MCPB, "pack", str(stage), str(out)], "mcpb pack")
    if not out.is_file():
        raise Failed(f"mcpb pack wrote no file at {out}")

    digest = sha256(out)
    Path(f"{out}.sha256").write_text(f"{digest}  {out.name}\n", encoding="utf-8")
    return [
        f"file: {out}",
        f"size: {out.stat().st_size} bytes",
        f"sha256: {digest}",
        f"version: {version}",
        f"platforms: {', '.join(platforms)}",
        f"darwin: {darwin_src} ({archs})",
        f"win32: {windows_src}",
        f"tools: {len(tools)} (read-only)",
        f"claude_desktop: {'>=' + args.desktop_floor if args.desktop_floor else 'no floor'}",
    ]


def parse_args(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--darwin-bin", help="path to a built macOS arm64 `ea` binary")
    ap.add_argument("--darwin-archive", help="path to the macOS release .tar.gz archive")
    ap.add_argument("--darwin-sha256", help="expected SHA-256 of --darwin-archive")
    ap.add_argument("--windows-bin", help="path to a built Windows x86_64 `ea.exe` binary")
    ap.add_argument("--windows-archive", help="path to the Windows release .zip archive")
    ap.add_argument("--windows-sha256", help="expected SHA-256 of --windows-archive")
    ap.add_argument("--sha256sums", help="SHA256SUMS file to verify archive inputs against")
    ap.add_argument("--host-ea", help="path to an `ea` binary runnable on this host (for Linux CI)")
    ap.add_argument("--darwin-only", action="store_true",
                    help="build a local macOS-only bundle (never for a cross-platform release)")
    ap.add_argument("--out-dir", help="output directory (default: target/mcpb)")
    ap.add_argument("--out", help="explicit output .mcpb file path")
    ap.add_argument("--homepage", default=REPOSITORY)
    ap.add_argument("--desktop-floor", metavar="VERSION",
                    help="the oldest Claude Desktop that may install the file")
    return ap.parse_args(argv)


def main():
    a = parse_args()
    if a.darwin_bin and a.darwin_archive:
        print("give --darwin-bin or --darwin-archive, not both", file=sys.stderr)
        return 2
    if a.windows_bin and a.windows_archive:
        print("give --windows-bin or --windows-archive, not both", file=sys.stderr)
        return 2
    if a.darwin_only and (a.windows_bin or a.windows_archive):
        print("--darwin-only cannot be combined with --windows-bin or --windows-archive", file=sys.stderr)
        return 2
    if not a.darwin_only and not (a.windows_bin or a.windows_archive):
        print("cross-platform bundle needs --windows-archive (with checksum) or --windows-bin; "
              "pass --darwin-only for a local macOS-only test bundle", file=sys.stderr)
        return 2
    try:
        lines = build(a)
    except Failed as e:
        print(e, file=sys.stderr)
        return e.code
    except subprocess.TimeoutExpired as e:
        print(f"timed out: {e}", file=sys.stderr)
        return 1
    print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())
