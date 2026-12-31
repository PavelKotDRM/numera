"""Package built Numera programs locally. Only the Python 3.11+ standard library is needed.

Build the host release binaries first. For Linux cross-builds, also build
--target x86_64-unknown-linux-gnu before selecting that target here.
"""
import argparse
from hashlib import sha256
import io
import json
from pathlib import Path
import subprocess
import tarfile
import tomllib
from urllib.parse import urlsplit
import zipfile

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "target"
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
BINS = ("numera", "numera-http", "numera-gui")
PLATFORMS = {
    "x86_64-pc-windows-msvc": "windows-x64",
    "x86_64-unknown-linux-gnu": "linux-x64",
    "aarch64-apple-darwin": "macos-arm64",
    "x86_64-apple-darwin": "macos-x64",
}
HOST = subprocess.check_output(["rustc", "-vV"], encoding="utf-8", cwd=ROOT).split("host: ")[1].splitlines()[0]


def files(*patterns):
    return {p.relative_to(ROOT).as_posix(): p.read_bytes()
            for pattern in patterns for p in ROOT.glob(pattern) if p.is_file() and not p.is_symlink()}


def notice_source(package, folder):
    """Find the license search boundary and the exact source of a crate."""
    source = package["source"] or ""
    if not source.startswith("git+"):
        return folder, f"https://crates.io/crates/{package['name']}/{package['version']}"

    # Git workspaces may share notices at the repository root. Cargo records
    # the resolved commit after '#', even when a branch was requested.
    root = next(p for p in (folder, *folder.parents) if (p / ".git").exists())
    url = urlsplit(source.removeprefix("git+"))
    if url.netloc != "github.com" or not url.fragment:
        return root, source
    repo = url.path.removesuffix(".git")
    link = f"https://github.com{repo}/tree/{url.fragment}"
    if folder != root:
        link += "/" + folder.relative_to(root).as_posix()
    return root, link


def tonic_license(folder, packages, package):
    """The two prost adapters omit their workspace's MIT text from the crate."""
    for candidate in packages:
        if (candidate["name"] != "tonic" or candidate["version"] != package["version"]
                or candidate["repository"] != package["repository"]
                or candidate["license"] != package["license"]):
            continue
        sibling = Path(candidate["manifest_path"]).parent
        if sibling.parent != folder.parent:
            continue
        revisions = [p / ".cargo_vcs_info.json" for p in (folder, sibling)]
        if all(p.is_file() for p in revisions):
            hashes = [json.loads(p.read_bytes())["git"]["sha1"] for p in revisions]
            if hashes[0] == hashes[1] and (sibling / "LICENSE").is_file():
                return sibling / "LICENSE"
    return None


def third_party(triple):
    # Cross builds may use tools which are only built on the host.
    packages = {}
    for platform in sorted({triple, HOST}):
        metadata = json.loads(subprocess.check_output(
            ["cargo", "metadata", "--locked", "--offline", "--format-version", "1",
             "--filter-platform", platform], cwd=ROOT))
        packages.update((p["id"], p) for p in metadata["packages"])
    root = metadata["resolve"]["root"]
    # cargo metadata alone can list feature-unified packages outside this
    # target's actual build. Match crate names and versions in the build tree.
    tree = subprocess.check_output(
        ["cargo", "tree", "--locked", "--offline", "--target", triple, "--prefix", "none",
         "--edges", "normal,build", "--format", "{p}"], cwd=ROOT, encoding="utf-8")
    used = {(name, version.removeprefix("v")) for name, version, *_ in
            (line.split() for line in tree.splitlines() if line.strip())}

    # Include original notices in a single searchable UTF-8 file. Identical
    # license texts are shared and referenced by their section number.
    index = ["Numera bundled Rust dependencies and build tools", triple, ""]
    texts = {}
    missing = []
    included = set()
    for package in sorted(packages.values(), key=lambda p: p["id"]):
        if (package["name"], package["version"]) not in used or package["id"] == root:
            continue
        folder = Path(package["manifest_path"]).parent
        boundary, source = notice_source(package, folder)
        name = f'{package["name"]} {package["version"]}'
        included.add((package["name"], package["version"]))
        paths = {p for directory in {folder, boundary} for p in directory.iterdir()
                 if p.is_file() and p.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT"))}
        if package.get("license_file"):
            paths.add(folder / package["license_file"])
        if package["name"] == "epaint_default_fonts":
            paths.update(p for p in folder.rglob("*.txt") if p.is_file())
        if not paths and package["name"] in {"tonic-prost", "tonic-prost-build"}:
            shared = tonic_license(folder, packages.values(), package)
            if shared:
                paths.add(shared)
                boundary = shared.parent
        refs = []
        for path in sorted(paths):
            if path.is_symlink() or not path.resolve().is_relative_to(boundary.resolve()):
                continue
            content = path.read_text(encoding="utf-8-sig", errors="replace").strip()
            if content:
                section = str(texts.setdefault(content, len(texts) + 1))
                if section not in refs:
                    refs.append(section)
        if not refs:
            if package["license"] in {"MIT OR Apache-2.0", "Apache-2.0"}:
                refs.append("Apache-2.0 in LICENSE")
            elif package["license"] == "BSL-1.0":
                refs.append("Boost Software License - Version 1.0 below")
            else:
                missing.append(name)
        index.append(f"{name} | {package['license'] or 'see license file'} | {', '.join(refs)}")
        index.append(source)
    for content, section in texts.items():
        index.extend(["", f"------------------ [{section}] ------------------", content])
    assert len(used - included) == 1, used - included
    if "windows" in triple:
        assert any(t.startswith("Boost Software License - Version 1.0") for t in texts)
    print(f"{triple} | {len(used)-1} packages | {len(texts)} distinct notices | metadata only {missing}")
    return ("\n".join(index) + "\n").encode()


def binary_files(triple, static_crt):
    suffix = ".exe" if "windows" in triple else ""
    portable = static_crt and "windows" in triple
    build = (OUT if triple == HOST and not portable else OUT / triple) / "release"
    host = OUT / "release" / ("numera.exe" if "windows" in HOST else "numera")
    if triple == HOST:
        host = build / ("numera" + suffix)
    data = files("README.md", "LICENSE", "CHANGELOG.md", "api/numera.proto", "Docs/*.md", "Docs/examples.html", "Docs/units.html", "examples/*.jsonl", "examples/dictionaries.json")
    for name in BINS:
        exe = (build / (name + suffix)).read_bytes()
        if "windows" in triple:
            assert exe.startswith(b"MZ")
            if portable:
                assert b"VCRUNTIME140.DLL" not in exe.upper(), f"Rebuild {name} with +crt-static"
        elif "linux" in triple:
            assert exe.startswith(b"\x7fELF") and exe[4:6] == b"\x02\x01" and exe[18:20] == b"\x3e\x00"
        elif "apple" in triple:
            assert exe[:4] == bytes.fromhex("cffaedfe"), f"Expected a 64-bit Mach-O for {name}"
            expected = 0x0100000C if triple.startswith("aarch64-") else 0x01000007
            assert int.from_bytes(exe[4:8], "little") == expected
        data[name + suffix] = exe
    assert subprocess.check_output([host, "--version"], cwd=ROOT).decode().strip().endswith(" " + VERSION)
    schemas = json.loads(subprocess.check_output([host, "schema"], cwd=ROOT))
    catalog = json.loads(subprocess.check_output([host, "catalog"], cwd=ROOT))
    assert schemas["rules_version"] == catalog["rules_version"]
    for name, value in [("catalog", catalog), ("request.schema", schemas["request"]),
                        ("response.schema", schemas["response"])]:
        data[f"api/{name}.json"] = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode()
    data["THIRD-PARTY-NOTICES.txt"] = third_party(triple)
    return data


def package(target, static_crt=False):
    source = target == "source"
    platform = "source" if source else PLATFORMS[target]
    base = f"Numera-{VERSION}-{platform}"
    data = (files("Cargo.toml", "Cargo.lock", ".gitignore", "LICENSE", "build.rs", "api/numera.proto", "*.md", "Docs/*.md",
                  ".github/**/*.yml", "locales/*.lang", "build_support/*.rs",
                  "examples/*.rs", "examples/*.html", "Docs/examples.html", "Docs/units.html", "examples/*.jsonl", "examples/dictionaries.json", "src/**/*.rs", "tests/**/*.rs",
                  "src/**/*.tsv", "tests/*.proptest-regressions", "tests/fixtures/*.tsv", "scripts/*.py", "scripts/*.ps1")
            if source else binary_files(target, static_crt))
    assert all(name in data for name in ("README.md", "LICENSE", "Docs/api-v1.md", "Docs/acceptance.md"))
    data["SHA256SUMS.txt"] = "".join(f"{sha256(b).hexdigest()}  {n}\n" for n, b in sorted(data.items())).encode()
    if source or "windows" in target:
        path = OUT / (base + ".zip")
        with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
            for name, content in sorted(data.items()):
                archive.writestr(name, content)
        with zipfile.ZipFile(path) as archive:
            assert set(archive.namelist()) == set(data)
            assert all(archive.read(k) == v for k, v in data.items())
    else:
        path = OUT / (base + ".tar.gz")
        with tarfile.open(path, "w:gz") as archive:
            for name, content in sorted(data.items()):
                item = tarfile.TarInfo(f"{base}/{name}")
                item.mode = 0o755 if name in BINS else 0o644
                item.size = len(content)
                archive.addfile(item, io.BytesIO(content))
        with tarfile.open(path) as archive:
            for k, v in data.items():
                member = archive.getmember(f"{base}/{k}")
                assert archive.extractfile(member).read() == v
                if k in BINS:
                    assert member.mode == 0o755
    print(f"{path.name} | {len(data)} files verified | {sha256(path.read_bytes()).hexdigest()}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--static-crt", action="store_true", help="Use explicit Windows target built with +crt-static")
    parser.add_argument("targets", nargs="+", choices=(*PLATFORMS, "source"))
    OUT.mkdir(exist_ok=True)
    args = parser.parse_args()
    for selected in args.targets:
        package(selected, args.static_crt)
