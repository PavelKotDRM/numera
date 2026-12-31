"""Regression checks for the archive verifier. No packaged code runs here."""
from hashlib import sha256
import io
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import warnings
import zipfile

import verify_package as verifier


class VerifyArchive(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        stem = f"Numera-{verifier.VERSION}"
        self.zip = Path(directory.name) / f"{stem}-windows-x64.zip"
        self.tar = Path(directory.name) / f"{stem}-linux-x64.tar.gz"
        self.files = {name: b"content" for name in (
            "README.md", "LICENSE", "CHANGELOG.md", "Docs/api-v1.md", "Docs/ci.md",
            "Docs/languages.md", "Docs/notation-v1.md", "Docs/examples.html",
            "Docs/units.html", "Docs/units-ru.md", "Docs/dictionaries-ru.md", "Docs/phones-ru.md",
            "Docs/server-ru.md", "examples/queries.jsonl", "examples/dictionaries.json",
            "numera.exe", "numera-http.exe", "numera-gui.exe", "THIRD-PARTY-NOTICES.txt",
        )}
        self.files["api/numera.proto"] = (verifier.ROOT / "api/numera.proto").read_bytes()
        self.original = self.files.copy()

    def write_zip(self, extra=None):
        with zipfile.ZipFile(self.zip, "w") as archive:
            for name, value in self.files.items():
                archive.writestr(name, value)
            if extra:
                archive.writestr(extra, b"extra")
            archive.writestr(verifier.MANIFEST, "".join(
                f"{sha256(content).hexdigest()}  {name}\n" for name, content in sorted(self.original.items())
            ))

    def test_exact_hashes_and_file_set(self):
        self.write_zip()
        self.assertEqual(verifier.contents(self.zip), self.files)
        self.write_zip("unexpected.txt")
        with self.assertRaisesRegex(ValueError, "checksum"):
            verifier.contents(self.zip)

    @patch.object(verifier, "smoke")
    def test_stale_grpc_contract_is_rejected_even_with_matching_hashes(self, smoke):
        self.files["api/numera.proto"] = b"old"
        self.original = self.files.copy()
        self.write_zip()
        with self.assertRaisesRegex(ValueError, "gRPC contract"):
            verifier.verify(self.zip, native=True)
        smoke.assert_not_called()

    @patch.object(verifier, "smoke")
    def test_modified_binary_is_never_run(self, smoke):
        self.files["numera.exe"] = b"changed"
        self.write_zip()
        with self.assertRaisesRegex(ValueError, "checksum"):
            verifier.verify(self.zip, native=True)
        smoke.assert_not_called()

    def test_invalid_or_duplicate_paths(self):
        for name in ("../outside", "/absolute", "C:/file", "dir\\file", "dir//file"):
            with self.subTest(name=name):
                self.write_zip(name.replace("\\", "/"))
                if "\\" in name:
                    # Preserve the noncanonical header on Windows too.
                    self.zip.write_bytes(self.zip.read_bytes().replace(b"dir/file", b"dir\\file"))
                with self.assertRaisesRegex(ValueError, "Unexpected path"):
                    verifier.contents(self.zip)
        with warnings.catch_warnings():
            warnings.simplefilter("ignore", UserWarning)
            self.write_zip("README.md")
        with self.assertRaisesRegex(ValueError, "Duplicate entry"):
            verifier.contents(self.zip)

    def test_tar_requires_regular_executable(self):
        name = self.tar.name.removesuffix(".tar.gz") + "/numera"
        for kind, reason in ((tarfile.REGTYPE, "executable bit"), (tarfile.SYMTYPE, "Invalid member")):
            with self.subTest(kind=kind):
                entry = tarfile.TarInfo(name)
                entry.mode = 0o644
                entry.type = kind
                with tarfile.open(self.tar, "w:gz") as archive:
                    archive.addfile(entry, io.BytesIO())
                with self.assertRaisesRegex(ValueError, reason):
                    verifier.contents(self.tar)

    def test_linux_accessibility_dependencies(self):
        index = (b"accesskit_unix 0.24.2 | MIT OR Apache-2.0 | 1\n"
                 b"atspi 0.31.0 | Apache-2.0 OR MIT | 2\n"
                 b"zbus 6.11.0 | MIT | 3\n")
        verifier.verify_linux_dependencies(index)
        for crate in (b"accesskit_unix", b"atspi", b"zbus"):
            with self.subTest(missing=crate), self.assertRaisesRegex(ValueError, "Missing Linux"):
                verifier.verify_linux_dependencies(index.replace(crate, b"other"))
        with self.assertRaisesRegex(ValueError, "zbus 6"):
            verifier.verify_linux_dependencies(index + b"zbus 5.19.2 | MIT | 3\n")
        for crate in (b"zvariant", b"zvariant_derive", b"zbus_names"):
            with self.subTest(obsolete=crate), self.assertRaisesRegex(ValueError, "Unmaintained"):
                verifier.verify_linux_dependencies(index + crate + b" 5.0.0 | MIT | 3\n")


if __name__ == "__main__":
    unittest.main()
