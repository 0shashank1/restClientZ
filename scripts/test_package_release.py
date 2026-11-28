#!/usr/bin/env python3
"""Local tests for the release packaging contract (M7-T6)."""

import hashlib
import io
import tempfile
import unittest
import zipfile
from contextlib import redirect_stdout
from pathlib import Path

from package_release import asset_name, create_archive, main, release_assets, write_sha256sums

TRIPLES = (
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "aarch64-unknown-linux-gnu",
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-musl",
    "x86_64-unknown-linux-musl",
    "aarch64-pc-windows-msvc",
    "x86_64-pc-windows-msvc",
)


class PackageReleaseTests(unittest.TestCase):
    def test_asset_names_match_the_extension_contract(self):
        for triple in TRIPLES:
            archive = "zip" if triple.endswith("windows-msvc") else "tar.gz"
            self.assertEqual(
                asset_name("0.1.0", triple, archive),
                f"restclient-lsp-0.1.0-{triple}.{archive}",
            )

    def test_archives_store_binaries_at_the_root(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            binaries = [root / "restclient-lsp", root / "restclient"]
            for binary in binaries:
                binary.write_bytes(b"binary")
            create_archive(root / "asset.zip", binaries, "zip")
            with zipfile.ZipFile(root / "asset.zip") as bundle:
                self.assertEqual(sorted(bundle.namelist()), ["restclient", "restclient-lsp"])
            create_archive(root / "asset.tar.gz", binaries, "tar.gz")
            self.assertTrue((root / "asset.tar.gz").read_bytes().startswith(b"\x1f\x8b"))

    def test_checksums_are_gnu_sha256sum_compatible(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            asset = root / "restclient-lsp-0.1.0-x86_64-unknown-linux-gnu.tar.gz"
            asset.write_bytes(b"archive")
            write_sha256sums(root / "SHA256SUMS", [asset])
            digest = hashlib.sha256(b"archive").hexdigest()
            self.assertEqual(
                (root / "SHA256SUMS").read_text(), f"{digest}  {asset.name}\n"
            )
            self.assertEqual(release_assets(root), [asset])

    def test_cli_name_subcommand_prints_exact_asset(self):
        output = io.StringIO()
        with redirect_stdout(output):
            status = main(
                [
                    "name",
                    "--version",
                    "1.2.3",
                    "--target",
                    "aarch64-pc-windows-msvc",
                    "--archive",
                    "zip",
                ]
            )
        self.assertEqual(status, 0)
        self.assertEqual(output.getvalue().strip(), "restclient-lsp-1.2.3-aarch64-pc-windows-msvc.zip")


if __name__ == "__main__":
    unittest.main()
