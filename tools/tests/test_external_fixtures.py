# SPDX-License-Identifier: GPL-2.0-only

import hashlib
import importlib.util
import io
from pathlib import Path
import re
import sys
import tarfile
import tempfile
import unittest
from unittest import mock

TOOL_PATH = Path(__file__).resolve().parents[1] / "external_fixtures.py"
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")


def load_module():
    spec = importlib.util.spec_from_file_location("external_fixtures", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    sys.modules["external_fixtures"] = mod
    spec.loader.exec_module(mod)
    return mod


MOD = load_module()


class _FakeResp:
    def __init__(self, data: bytes):
        self._buf = io.BytesIO(data)
        self.headers = {"Content-Length": str(len(data))}

    def read(self, n=-1):
        return self._buf.read(n)

    def __enter__(self):
        return self

    def __exit__(self, *_a):
        return False


class ExternalFixturesTests(unittest.TestCase):
    def test_pinned_sha256_constants_are_valid_hex64(self):
        for spec in (MOD.SOURCE, MOD.UTILS_43, MOD.UTILS_57):
            self.assertRegex(spec["sha256"], HEX64_RE, spec["name"])
        for name, _url, digest in MOD.PE_SBAT_FIXTURES:
            self.assertRegex(digest, HEX64_RE, name)

    def test_sha256_file_matches_hashlib(self):
        payload = b"nv-uefi-unlocker fixture payload\n" * 100
        with tempfile.TemporaryDirectory() as td:
            p = Path(td) / "sample.bin"
            p.write_bytes(payload)
            self.assertEqual(MOD.sha256_file(p), hashlib.sha256(payload).hexdigest())

    def test_ensure_download_cache_input_dir_and_network_paths(self):
        payload = b"hello pinned artifact"
        spec = {
            "name": "artifact.bin",
            "url": "https://example.invalid/artifact.bin",
            "sha256": hashlib.sha256(payload).hexdigest(),
        }
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            inputs = root / "inputs"
            input_dir = root / "preseed"

            # 1. Mocked download succeeds and removes .part file.
            with mock.patch.object(MOD.urllib.request, "urlopen", return_value=_FakeResp(payload)) as m_open:
                got = MOD.ensure_download(spec, inputs, None)
            self.assertEqual(got, inputs / "artifact.bin")
            self.assertEqual(got.read_bytes(), payload)
            self.assertFalse((inputs / "artifact.bin.part").exists())
            self.assertEqual(m_open.call_count, 1)

            # 2. Cache hit skips network completely.
            with mock.patch.object(MOD.urllib.request, "urlopen", side_effect=AssertionError("must not fetch")):
                self.assertEqual(MOD.ensure_download(spec, inputs, None), got)

            # 3. --input-dir hit copies verified file without network.
            inputs2 = root / "inputs2"
            input_dir.mkdir()
            (input_dir / "artifact.bin").write_bytes(payload)
            with mock.patch.object(MOD.urllib.request, "urlopen", side_effect=AssertionError("must not fetch")):
                got2 = MOD.ensure_download(spec, inputs2, input_dir)
            self.assertEqual(got2.read_bytes(), payload)

            # 4. SHA-256 mismatch raises SystemExit and removes .part.
            inputs3 = root / "inputs3"
            with mock.patch.object(MOD.urllib.request, "urlopen", return_value=_FakeResp(b"corrupted")):
                with self.assertRaises(SystemExit):
                    MOD.ensure_download(spec, inputs3, None)
            self.assertFalse((inputs3 / "artifact.bin").exists())
            self.assertFalse((inputs3 / "artifact.bin.part").exists())

            # 5. Network error cleans up .part.
            inputs4 = root / "inputs4"
            with mock.patch.object(MOD.urllib.request, "urlopen", side_effect=OSError("boom")):
                with self.assertRaises(OSError):
                    MOD.ensure_download(spec, inputs4, None)
            self.assertFalse((inputs4 / "artifact.bin.part").exists())

    def _build_source_tar_xz(self, path: Path, families: list[str]) -> None:
        with tarfile.open(path, "w:xz") as tf:
            for fam in families:
                name = f"{MOD.BINDATA_ROOT}/g_bindata_kgspGetBinArchiveBooterLoadUcode_{fam}.c"
                data = f"// {fam}\n".encode("utf-8")
                ti = tarfile.TarInfo(name=name)
                ti.size = len(data)
                tf.addfile(ti, io.BytesIO(data))

    def test_extract_bindata_extracts_all_and_rejects_missing_family(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            full_tar = root / "full.tar.xz"
            self._build_source_tar_xz(full_tar, MOD.FALCGEN_FAMILIES)
            out_dir = root / "pt"
            MOD.extract_bindata(full_tar, out_dir)
            for fam in MOD.FALCGEN_FAMILIES:
                f = out_dir / "bindata" / MOD.BINDATA_ROOT / f"g_bindata_kgspGetBinArchiveBooterLoadUcode_{fam}.c"
                self.assertEqual(f.read_text(encoding="utf-8"), f"// {fam}\n")

            short_tar = root / "short.tar.xz"
            self._build_source_tar_xz(short_tar, MOD.FALCGEN_FAMILIES[:-1])
            with self.assertRaises(SystemExit):
                MOD.extract_bindata(short_tar, root / "pt_short")


if __name__ == "__main__":
    unittest.main()
