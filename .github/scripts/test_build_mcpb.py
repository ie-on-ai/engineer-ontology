"""Tests for build-mcpb.py: run with `python3 -I .github/scripts/test_build_mcpb.py`."""
import hashlib
import importlib.util
import io
import stat
import subprocess
import sys
import tarfile
import tempfile
import unittest
import zipfile
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "build-mcpb.py"
HOMEPAGE = "https://github.com/ie-on-ai/engineer-ontology"


def load():
    spec = importlib.util.spec_from_file_location("build_mcpb", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


class Manifest(unittest.TestCase):
    def setUp(self):
        self.build = load()

    def manifest(self, platforms=("darwin", "win32"), tools=(), desktop_floor="1.2.3"):
        return self.build.manifest("0.7.0", list(platforms), list(tools), desktop_floor, HOMEPAGE)

    def test_dual_platform_manifest_uses_platform_overrides_without_decide(self):
        m = self.manifest()
        args = ["mcp", "--root", "${__dirname}/workbench", "--guides", "${__dirname}"]
        self.assertEqual(m["server"], {
            "type": "binary",
            "entry_point": "server/ea",
            "mcp_config": {
                "command": "${__dirname}/server/ea",
                "args": args,
                "platform_overrides": {
                    "darwin": {"command": "${__dirname}/server/ea", "args": args},
                    "win32": {"command": "${__dirname}/server/ea.exe", "args": args},
                },
            },
        })
        self.assertNotIn("--decide", args)
        self.assertEqual(m["compatibility"], {"platforms": ["darwin", "win32"], "claude_desktop": ">=1.2.3"})
        self.assertEqual((m["manifest_version"], m["name"], m["version"]), ("0.3", "engineer-ontology", "0.7.0"))
        self.assertEqual(m["author"], {"name": "IE on AI"})
        self.assertEqual(m["license"], "MIT")

    def test_darwin_only_manifest_omits_win32_override(self):
        m = self.manifest(platforms=("darwin",), desktop_floor=None)
        self.assertEqual(m["compatibility"], {"platforms": ["darwin"]})
        self.assertNotIn("platform_overrides", m["server"]["mcp_config"])

    def test_version_comes_from_ea_cargo_toml(self):
        with tempfile.TemporaryDirectory() as tmp:
            cargo = Path(tmp) / "Cargo.toml"
            cargo.write_text('[package]\nname = "ea"\nversion = "9.8.7"\n', encoding="utf-8")
            self.assertEqual(self.build.cargo_version(cargo), "9.8.7")

    def test_the_floor_is_given_never_read_from_this_computer(self):
        self.assertIsNone(self.build.parse_args(["--darwin-only"]).desktop_floor)
        given = self.build.parse_args(["--darwin-only", "--desktop-floor", "1.2.3"])
        self.assertEqual(given.desktop_floor, "1.2.3")
        self.assertFalse(hasattr(self.build, "desktop_version"))

    def test_writing_tools_are_refused(self):
        tools = [
            {"name": "ea_check", "description": "Check.", "annotations": {"readOnlyHint": True, "destructiveHint": False}},
            {"name": "ea_decide", "description": "Write.", "annotations": {"readOnlyHint": False, "destructiveHint": False}},
        ]
        with self.assertRaises(self.build.Failed) as raised:
            self.build.check_readonly_tools(tools)
        self.assertIn("ea_decide", str(raised.exception))


class PrivatePaths(unittest.TestCase):
    def setUp(self):
        self.build = load()
        self.home = Path("/opt/builder")
        self.root = self.home / "src" / "engineer-ontology"

    def test_the_build_maps_the_builders_folders_away(self):
        flags = self.build.rustflags(self.home, self.root, "").split()
        self.assertEqual(flags, [
            "--remap-path-prefix=/opt/builder=/home",
            "--remap-path-prefix=/opt/builder/src/engineer-ontology=/engineer-ontology",
        ])

    def test_cargo_and_rustup_folders_outside_home_are_mapped(self):
        env = {"CARGO_HOME": "/scratch/cargo", "RUSTUP_HOME": "/scratch/rustup"}
        flags = self.build.rustflags(self.home, self.root, "", env).split()
        self.assertIn("--remap-path-prefix=/scratch/cargo=/cargo", flags)
        self.assertIn("--remap-path-prefix=/scratch/rustup=/rustup", flags)
        self.assertEqual(flags[-1], "--remap-path-prefix=/opt/builder/src/engineer-ontology=/engineer-ontology")

    def test_a_program_holding_the_builders_home_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            program = Path(tmp) / "ea"
            program.write_bytes(b"\x00code\x00/opt/builder/.cargo/x.rs\x00")
            with self.assertRaises(self.build.Failed) as raised:
                self.build.check_no_private_path(program, [self.home])
            self.assertIn("1 time", str(raised.exception))
            self.assertNotIn("builder", str(raised.exception))


class ArchiveExtraction(unittest.TestCase):
    def setUp(self):
        self.build = load()
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)

    def make_windows_zip(self, ea_bytes=b"MZ\x90\x00windows-binary"):
        path = self.tmp / "engineer-ontology-v0.7.0-x86_64-pc-windows-msvc.zip"
        with zipfile.ZipFile(path, "w") as z:
            z.writestr("engineer-ontology-v0.7.0-x86_64-pc-windows-msvc/ea.exe", ea_bytes)
            z.writestr("engineer-ontology-v0.7.0-x86_64-pc-windows-msvc/THIRD-PARTY-LICENSES.md", "# Third-party licenses\n")
        return path

    def make_darwin_tar(self, ea_bytes=b"\xcf\xfa\xed\xfedarwin-binary"):
        path = self.tmp / "engineer-ontology-v0.7.0-aarch64-apple-darwin.tar.gz"
        with tarfile.open(path, "w:gz") as t:
            for name, data, mode in (
                ("engineer-ontology-v0.7.0-aarch64-apple-darwin/ea", ea_bytes, 0o755),
                ("engineer-ontology-v0.7.0-aarch64-apple-darwin/THIRD-PARTY-LICENSES.md", b"# Third-party licenses\n", 0o644),
            ):
                info = tarfile.TarInfo(name)
                info.size = len(data)
                info.mode = mode
                t.addfile(info, io.BytesIO(data))
        return path

    def test_windows_archive_requires_matching_sha256(self):
        archive = self.make_windows_zip()
        sums = self.tmp / "SHA256SUMS"
        sums.write_text(f"{sha256_bytes(archive.read_bytes())}  {archive.name}\n", encoding="utf-8")
        out = self.tmp / "ea.exe"
        self.build.extract_from_archive(archive, "ea.exe", out, expected_sha256=None, sums_file=sums)
        self.assertEqual(out.read_bytes(), b"MZ\x90\x00windows-binary")

        # Wrong digest is refused before unpacking.
        bad = self.tmp / "bad.exe"
        with self.assertRaises(self.build.Failed) as raised:
            self.build.extract_from_archive(archive, "ea.exe", bad, expected_sha256="0" * 64, sums_file=None)
        self.assertIn("SHA-256", str(raised.exception))
        self.assertFalse(bad.exists())

    def test_windows_archive_without_checksum_is_refused(self):
        archive = self.make_windows_zip()
        with self.assertRaises(self.build.Failed) as raised:
            self.build.extract_from_archive(archive, "ea.exe", self.tmp / "ea.exe", expected_sha256=None, sums_file=None)
        self.assertEqual(raised.exception.code, 2)

    def test_windows_binary_with_vcruntime_is_refused(self):
        archive = self.make_windows_zip(b"MZ\x90\x00vcruntime140.dll\x00")
        digest = sha256_bytes(archive.read_bytes())
        out = self.tmp / "ea.exe"
        self.build.extract_from_archive(archive, "ea.exe", out, expected_sha256=digest, sums_file=None)
        with self.assertRaises(self.build.Failed) as raised:
            self.build.check_windows_binary(out)
        self.assertIn("Visual C++", str(raised.exception))

    def test_darwin_archive_extracts_binary_and_notices(self):
        archive = self.make_darwin_tar()
        digest = sha256_bytes(archive.read_bytes())
        out = self.tmp / "ea"
        notices = self.tmp / "THIRD-PARTY-LICENSES.md"
        self.build.extract_from_archive(archive, "ea", out, expected_sha256=digest, sums_file=None, notices_out=notices)
        self.assertEqual(out.read_bytes(), b"\xcf\xfa\xed\xfedarwin-binary")
        self.assertEqual(stat.S_IMODE(out.stat().st_mode), 0o755)
        self.assertIn("# Third-party licenses", notices.read_text(encoding="utf-8"))

    def test_archive_with_traversal_is_refused(self):
        path = self.tmp / "bad.zip"
        with zipfile.ZipFile(path, "w") as z:
            z.writestr("../outside.txt", b"x")
        digest = sha256_bytes(path.read_bytes())
        with self.assertRaises(self.build.Failed) as raised:
            self.build.extract_from_archive(path, "ea.exe", self.tmp / "ea.exe", expected_sha256=digest, sums_file=None)
        self.assertIn("unsafe", str(raised.exception))


class Usage(unittest.TestCase):
    def run_script(self, *args):
        return subprocess.run([sys.executable, "-I", str(SCRIPT), *args], capture_output=True, text=True)

    def test_dual_platform_requires_windows_source(self):
        r = self.run_script()
        self.assertEqual(r.returncode, 2, r.stderr)
        self.assertIn("--windows", r.stderr)

    def test_conflicting_darwin_sources_are_refused(self):
        r = self.run_script("--darwin-bin", "a", "--darwin-archive", "b", "--darwin-only")
        self.assertEqual(r.returncode, 2, r.stderr)

    def test_darwin_only_rejects_windows_source(self):
        r = self.run_script("--darwin-only", "--windows-bin", "a")
        self.assertEqual(r.returncode, 2, r.stderr)


if __name__ == "__main__":
    unittest.main()
