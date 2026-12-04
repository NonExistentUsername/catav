#!/usr/bin/env python3
"""Writes THIRD-PARTY-NOTICES.txt for a Catav binary: every crate it is built from (name,
version, license, where it lives), each license file those crates ship (once per distinct text),
and the notices of the data it carries (the Noto fonts' OFL, the time zone table's public-domain
note, and on Windows CLDR's Windows zones' Unicode License: only the Windows build keeps that table).

    scripts/third-party-notices.py --target x86_64-pc-windows-msvc -o THIRD-PARTY-NOTICES.txt
    scripts/third-party-notices.py --target x86_64-unknown-linux-gnu -o THIRD-PARTY-NOTICES.txt

The crate list is `cargo metadata --locked --filter-platform <target>`: the package's normal
dependencies for that target, followed to the end (build scripts' and tests' dependencies are
left out; proc macros are kept, to be on the safe side). The texts are the files each crate's
source ships (LICENSE*, LICENCE*, COPYING*, COPYRIGHT*, NOTICE*, UNLICENSE*), from cargo's own
download, so nothing is fetched here. A crate that ships none stops the script: its notice
would be missing. Same Cargo.lock, same output (no dates, sorted). Standard library only.
"""

import argparse
import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LICENSE_NAME = re.compile(r"^(LICEN[CS]E|COPYING|COPYRIGHT|NOTICE|UNLICENSE)", re.IGNORECASE)
RULE = "=" * 78


def metadata(package_dir, target):
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target],
        cwd=package_dir,
        check=True,
        stdout=subprocess.PIPE,
    ).stdout
    return json.loads(out)


def crates(meta, root_name):
    """The third-party packages `root_name` is built from (normal dependencies, all the way)."""
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    root = next(p["id"] for p in meta["packages"] if p["name"] == root_name)
    seen, stack = set(), [root]
    while stack:
        node = stack.pop()
        if node in seen:
            continue
        seen.add(node)
        for dep in nodes[node]["deps"]:
            if any(kind["kind"] is None for kind in dep["dep_kinds"]):
                stack.append(dep["pkg"])
    # Workspace crates have no source: they're Catav's own (LICENSE).
    third = [packages[i] for i in seen if packages[i]["source"] is not None]

    def version(p):
        return [(0, int(x), "") if x.isdigit() else (1, 0, x) for x in re.split(r"[.+-]", p["version"])]

    return sorted(third, key=lambda p: (p["name"], version(p)))


def read_text(path):
    with open(path, encoding="utf-8", errors="replace") as f:
        return f.read().replace("\r\n", "\n").replace("\r", "\n").strip("\n") + "\n"


def license_files(package):
    folder = os.path.dirname(package["manifest_path"])
    found = []
    if package.get("license_file"):
        found.append(os.path.normpath(os.path.join(folder, package["license_file"])))
    for name in sorted(os.listdir(folder)):
        path = os.path.join(folder, name)
        if os.path.isfile(path) and LICENSE_NAME.match(name) and not name.endswith(".spdx"):
            found.append(path)
        # REUSE-style folders.
        if os.path.isdir(path) and name.upper() in ("LICENSES", "LICENCES"):
            found += [os.path.join(path, f) for f in sorted(os.listdir(path))]
    unique = []
    for path in found:
        if path not in unique:
            unique.append(path)
    return [(os.path.relpath(p, folder).replace(os.sep, "/"), p) for p in unique]


def comment_header(path):
    """The leading `#` lines of a data file, without the `#`."""
    lines = []
    for line in read_text(path).splitlines():
        if not line.startswith("#"):
            break
        lines.append(line[2:] if line.startswith("# ") else line[1:])
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--target", required=True, help="the Rust target, e.g. x86_64-pc-windows-msvc")
    parser.add_argument("--package", default="catav-desktop")
    parser.add_argument("-o", "--output", default="-")
    args = parser.parse_args()

    windows = "windows" in args.target
    meta = metadata(os.path.join(ROOT, "rust"), args.target)
    third = crates(meta, args.package)

    texts = {}  # whitespace-collapsed text -> [text, [(crate, file)]]
    missing = []
    for package in third:
        files = license_files(package)
        if not files:
            missing.append(f"{package['name']} {package['version']} ({package.get('license')})")
        for name, path in files:
            text = read_text(path)
            key = " ".join(text.split())
            texts.setdefault(key, [text, []])[1].append(f"{package['name']} {package['version']}: {name}")
    if missing:
        sys.exit("third-party-notices: no license file shipped by " + ", ".join(missing))

    out = []
    w = out.append
    w(f"Third-party notices for Catav ({args.package}, {args.target})")
    w("")
    w("Catav itself is under the MIT License (LICENSE.txt). It is built from, or carries:")
    w(f"- the {len(third)} Rust crates listed below, each under the license or licenses its authors")
    w("  chose (\"A OR B\": either one applies); their license files follow the list;")
    w("- subsets of the Noto Sans and Noto Sans JP fonts, under the SIL Open Font License 1.1")
    w("  (OFL-NotoSans.txt, and below);")
    if windows:
        w("- a table from the Unicode CLDR mapping Windows time zone names to IANA ids, under the")
        w("  Unicode License v3 (below);")
    w("- the IANA time zone database's zone.tab, which is in the public domain.")
    w("")
    w("Generated by scripts/third-party-notices.py from Catav's Cargo.lock.")
    w("")
    w(RULE)
    w("Rust crates")
    w(RULE)
    w("")
    name_width = max(len(f"{p['name']} {p['version']}") for p in third)
    for package in third:
        label = f"{package['name']} {package['version']}"
        line = f"{label.ljust(name_width)}  {package.get('license') or 'see its license file'}"
        if package.get("repository"):
            line += f"  {package['repository']}"
        w(line.rstrip())
    w("")
    w(RULE)
    w("The crates' license files")
    w(RULE)
    w("")
    w("Each distinct text is given once, after the crates and files it comes from.")
    for text, sources in sorted(texts.values(), key=lambda t: t[1][0]):
        w("")
        w("-" * 78)
        for source in sources:
            w(source)
        w("-" * 78)
        w("")
        w(text.rstrip("\n"))
    w("")
    w(RULE)
    w("Noto Sans and Noto Sans JP (subsets): SIL Open Font License 1.1")
    w(RULE)
    w("")
    w(read_text(os.path.join(ROOT, "rust/catav-draw/assets/fonts/OFL.txt")).rstrip("\n"))
    w("")
    if windows:
        w(RULE)
        w("Unicode CLDR: Windows time zone names (windowsZones.xml)")
        w(RULE)
        w("")
        w(comment_header(os.path.join(ROOT, "rust/catav-desktop/data/windows_zones.tsv")).rstrip("\n"))
        w("")
    w(RULE)
    w("The IANA time zone database (zone.tab)")
    w(RULE)
    w("")
    w("The zones' cities come from tzdata's zone.tab, which says of itself: \"This file is in the")
    w("public domain, so clarified as of 2009-05-17 by Arthur David Olson.\"")

    result = "\n".join(out) + "\n"
    if args.output == "-":
        sys.stdout.buffer.write(result.encode("utf-8"))
    else:
        with open(args.output, "w", encoding="utf-8", newline="\n") as f:
            f.write(result)


if __name__ == "__main__":
    main()
