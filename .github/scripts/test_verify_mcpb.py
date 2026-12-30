"""Tests for verify-mcpb.py: run with `python3 -I .github/scripts/test_verify_mcpb.py`."""
import hashlib
import importlib.util
import stat
import subprocess
import tempfile
import unittest
import zipfile
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "verify-mcpb.py"


def load():
    spec = importlib.util.spec_from_file_location("verify_mcpb", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class Scratch(unittest.TestCase):
    def setUp(self):
        self.verify = load()
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def archive(self, entries):
        path = self.root / "file.mcpb"
        with zipfile.ZipFile(path, "w") as z:
            for name, mode, data in entries:
                info = zipfile.ZipInfo(name)
                info.external_attr = mode << 16
                z.writestr(info, data)
        return path


class Unpack(Scratch):
    def refused(self, name, mode=stat.S_IFREG | 0o644):
        out = self.root / "out"
        with self.assertRaises(self.verify.CheckFailed) as raised:
            self.verify.unpack(self.archive([
                ("manifest.json", stat.S_IFREG | 0o644, b"{}"),
                (name, mode, b"x"),
            ]), out)
        self.assertIn("unsafe entry", str(raised.exception))
        self.assertFalse(out.exists() and any(out.iterdir()))

    def test_an_entry_above_the_folder_is_refused(self):
        self.refused("../outside.txt")
        self.refused("workbench/../../outside.txt")

    def test_an_entry_with_a_full_path_is_refused(self):
        self.refused("/tmp/outside.txt")
        self.refused("\\outside.txt")

    def test_a_link_is_refused(self):
        self.refused("workbench/link", stat.S_IFLNK | 0o777)

    def test_files_unpack_with_their_permissions_and_no_more(self):
        out = self.root / "out"
        self.verify.unpack(self.archive([
            ("server/ea", stat.S_IFREG | 0o755, b"program"),
            ("workbench/ontology.json", stat.S_IFREG | 0o644, b"{}"),
            ("server/odd", stat.S_IFREG | stat.S_ISUID | 0o755, b"y"),
        ]), out)
        if hasattr(stat, "S_IMODE") and self.verify.sys.platform != "win32":
            mode = lambda name: stat.S_IMODE((out / name).stat().st_mode)
            self.assertEqual(mode("server/ea"), 0o755)
            self.assertEqual(mode("workbench/ontology.json"), 0o644)
            self.assertEqual(mode("server/odd"), 0o755)


class PlatformResolution(Scratch):
    def test_resolves_platform_override_for_darwin_and_win32(self):
        manifest = {
            "server": {
                "type": "binary",
                "entry_point": "server/ea",
                "mcp_config": {
                    "command": "${__dirname}/server/ea",
                    "args": ["mcp", "--root", "${__dirname}/workbench"],
                    "platform_overrides": {
                        "win32": {
                            "command": "${__dirname}/server/ea.exe",
                            "args": ["mcp", "--root", "${__dirname}/workbench", "--guides", "${__dirname}"],
                        }
                    },
                },
            }
        }
        unpacked = self.root / "unpacked"
        cmd_mac = self.verify.resolve_command(manifest, unpacked, "darwin")
        self.assertEqual(cmd_mac, [f"{unpacked}/server/ea", "mcp", "--root", f"{unpacked}/workbench"])
        cmd_win = self.verify.resolve_command(manifest, unpacked, "win32")
        self.assertEqual(cmd_win, [
            f"{unpacked}/server/ea.exe", "mcp", "--root", f"{unpacked}/workbench", "--guides", str(unpacked)
        ])

    def test_decide_flag_in_manifest_is_refused(self):
        manifest = {
            "server": {
                "mcp_config": {
                    "command": "${__dirname}/server/ea",
                    "args": ["mcp", "--root", "${__dirname}/workbench", "--decide"],
                }
            }
        }
        with self.assertRaises(self.verify.CheckFailed) as raised:
            self.verify.check_readonly_config(manifest)
        self.assertIn("--decide", str(raised.exception))


class Checksum(Scratch):
    def setUp(self):
        super().setUp()
        self.file = self.root / "engineer-ontology-v0.7.0.mcpb"
        self.file.write_bytes(b"the bundle")
        self.digest = hashlib.sha256(b"the bundle").hexdigest()

    def test_sidecar_sha256_is_compared(self):
        Path(f"{self.file}.sha256").write_text(f"{self.digest}  {self.file.name}\n", encoding="utf-8")
        self.assertEqual(self.verify.check_checksum(self.file, None, None), "ok")
        Path(f"{self.file}.sha256").write_text(f"{'0' * 64}  {self.file.name}\n", encoding="utf-8")
        with self.assertRaises(self.verify.CheckFailed):
            self.verify.check_checksum(self.file, None, None)

    def test_sha256sums_file_is_compared(self):
        sums = self.root / "SHA256SUMS"
        sums.write_text(f"{'a' * 64}  other.tar.gz\n{self.digest}  {self.file.name}\n", encoding="utf-8")
        self.assertEqual(self.verify.check_checksum(self.file, None, sums), "ok")

    def test_given_digest_is_compared(self):
        self.assertEqual(self.verify.check_checksum(self.file, self.digest.upper(), None), "ok")
        with self.assertRaises(self.verify.CheckFailed):
            self.verify.check_checksum(self.file, "0" * 64, None)

    def test_nothing_to_compare_with_is_skip(self):
        self.assertEqual(self.verify.check_checksum(self.file, None, None), "skip")


@unittest.skipUnless(Path("/usr/bin/sandbox-exec").exists(), "the network sandbox is macOS only")
class ClosedNetwork(unittest.TestCase):
    def test_a_program_that_tries_the_network_is_stopped(self):
        verify = load()
        command = ["/usr/bin/sandbox-exec", "-p", verify.NO_NETWORK]
        tried = subprocess.run([*command, "/usr/bin/nc", "-z", "-w", "2", "127.0.0.1", "9"],
                               capture_output=True)
        self.assertEqual(tried.returncode, -9, tried)
        quiet = subprocess.run([*command, "/bin/echo", "fine"], capture_output=True)
        self.assertEqual((quiet.returncode, quiet.stdout), (0, b"fine\n"))


if __name__ == "__main__":
    unittest.main()
