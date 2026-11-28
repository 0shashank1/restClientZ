#!/usr/bin/env python3
"""Package release binaries and generate SHA256SUMS for restclientzed.

Asset names are the contract shared with the WASM extension (docs/DECISIONS.md
D-067): restclient-lsp-<version>-<target-triple>.{tar.gz|zip}. No third-party
Python packages are used so this works unchanged on every GitHub runner.
"""

import argparse
import hashlib
import sys
import tarfile
import zipfile
from pathlib import Path

ASSET_PREFIX = "restclient-lsp-"


def asset_name(version: str, target: str, archive: str) -> str:
    """Return the exact release asset filename."""
    return f"{ASSET_PREFIX}{version}-{target}.{archive}"


def sha256_hex(path: Path) -> str:
    """Return the lowercase SHA-256 digest of a file."""
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def create_archive(output: Path, files: list[Path], archive: str) -> None:
    """Write a gzip tar or deflate zip containing files at the archive root."""
    if archive == "zip":
        with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED) as bundle:
            for file in files:
                bundle.write(file, arcname=file.name)
        return
    if archive == "tar.gz":
        with tarfile.open(output, "w:gz") as bundle:
            for file in files:
                bundle.add(file, arcname=file.name)
        return
    raise ValueError(f"unsupported archive type: {archive}")


def write_sha256sums(output: Path, files: list[Path]) -> None:
    """Write GNU sha256sum-compatible lines for the given files."""
    lines = [f"{sha256_hex(file)}  {file.name}\n" for file in sorted(files)]
    output.write_text("".join(lines), encoding="utf-8")


def release_assets(directory: Path) -> list[Path]:
    """List downloaded release archives, excluding the checksum file."""
    return sorted(
        path
        for path in directory.iterdir()
        if path.is_file()
        and path.name.startswith(ASSET_PREFIX)
        and not path.name.endswith(".sha256")
    )


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)

    name = sub.add_parser("name", help="print an asset filename")
    name.add_argument("--version", required=True)
    name.add_argument("--target", required=True)
    name.add_argument("--archive", choices=("tar.gz", "zip"), required=True)

    package = sub.add_parser("package", help="package staged binaries")
    package.add_argument("--version", required=True)
    package.add_argument("--target", required=True)
    package.add_argument("--archive", choices=("tar.gz", "zip"), required=True)
    package.add_argument("--stage", type=Path, required=True)
    package.add_argument("--output", type=Path, required=True)

    sums = sub.add_parser("sums", help="generate SHA256SUMS from release assets")
    sums.add_argument("--input-dir", type=Path, required=True)
    sums.add_argument("--output", type=Path, required=True)
    return parser


def main(argv: list[str]) -> int:
    args = build_parser().parse_args(argv)
    if args.command == "name":
        print(asset_name(args.version, args.target, args.archive))
        return 0
    if args.command == "package":
        files = sorted(args.stage.iterdir())
        if not files:
            print("staging directory is empty", file=sys.stderr)
            return 1
        create_archive(args.output, files, args.archive)
        return 0
    write_sha256sums(args.output, release_assets(args.input_dir))
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
