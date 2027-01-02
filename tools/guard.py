#!/usr/bin/env python3
"""Keeps private files, paths and names out of the repository and out of a release.

  guard.py staged            what is about to be committed (pre-commit hook)
  guard.py all               every tracked file (CI)
  guard.py message FILE      a commit message (commit-msg hook)
  guard.py release [--sealed FILE] PATH...
                             a finished exe, pack, installer or folder. FILE is the encrypted pack
  guard.py hidden PACK PATH...   nothing of the plain pack can be read in the finished files

The maintainer can add a list of private names, one per line:
  git config screenlut.privatenames <file outside this repository>
Once that is set, a missing file is an error, never a silent pass.
"""

import gzip
import io
import json
import os
import re
import struct
import subprocess
import sys
import zipfile
import zlib

MAX_BYTES = 1024 * 1024
BLOCKED_TYPES = {
    ".xmp", ".lrtemplate", ".dng", ".cube", ".3dl", ".look", ".lut",
    ".csp", ".slpack", ".pfx", ".p12", ".pem", ".key", ".snk",
}
BINARY_ALLOWED = re.compile(r"^assets/(app\.ico|[\w./-]+\.png)$")
DRIVE_PATH = re.compile(r"(?<![A-Za-z])[A-Za-z]:\\{1,2}[A-Za-z0-9_][\w .-]{2,}[\\\w]")
USER_FOLDER = re.compile(r"(?i)[\\/](users|home)[\\/]{1,2}(?!runner\b|public\b|you\b)[a-z0-9_.-]{2,}[\\/]")
TABLE_HEAD = re.compile(r"(?m)^\s*LUT_[13]D_SIZE\s+\d+")
TABLE_ROW = re.compile(r"(?m)^\s*-?\d*\.?\d+(?:[eE]-?\d+)?(?:\s+-?\d*\.?\d+(?:[eE]-?\d+)?){2}\s*$")
PHOTO_PRESET = re.compile(r"<x:" r"xmpmeta\b|\bcrs:\w+\s*=")
SUBJECT = re.compile(
    r"^(feat|fix|refactor|perf|style|docs|test|chore|ci|build|revert)"
    r"(\((\*|[a-z0-9-]+)\))?!?: [^A-Z\s].*[^.\s]$"
)


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, check=True).stdout


def private_names():
    """The list as (words, joined). None when this PC has no list."""
    found = subprocess.run(
        ["git", "config", "--get", "screenlut.privatenames"], capture_output=True, text=True
    ).stdout.strip()
    path = os.environ.get("SCREENLUT_PRIVATE_NAMES") or found
    if not path:
        return None
    if not os.path.isfile(path):
        sys.exit("guard: the list of private names is set but missing. Nothing was checked.")
    names = []
    with open(path, encoding="utf-8") as lines:
        for line in lines:
            words = simple(line).split()
            if words:
                names.append(words)
    if not names:
        sys.exit("guard: the list of private names is empty.")
    return names


def simple(text):
    return re.sub(r"[\W_]+", " ", text.lower()).strip()


def has_private_name(text, names, whole_words=True):
    """Finds a name however its words are joined. Short single words need to stand alone."""
    spaced = f" {simple(text)} "
    joined = spaced.replace(" ", "")
    for words in names:
        glued = "".join(words)
        if f" {' '.join(words)} " in spaced:
            return True
        if len(words) > 1 and len(glued) >= 7 and glued in joined:
            return True
        if not whole_words and len(glued) >= 7 and glued in joined:
            return True
    return False


def check_file(path, data, names):
    """A list of problems. They never repeat a private name."""
    problems = []
    if os.path.splitext(path)[1].lower() in BLOCKED_TYPES or "hald" in os.path.basename(path).lower():
        problems.append("this file type never belongs here")
    if len(data) > MAX_BYTES:
        problems.append("larger than 1 MB")
    if names and has_private_name(path, names):
        problems.append("the file name holds a private name")
    if b"\0" in data[:8192]:
        if not BINARY_ALLOWED.match(path):
            problems.append("binary file that is not on the allow list")
        return problems
    text = data.decode("utf-8", "replace")
    if TABLE_HEAD.search(text) and len(TABLE_ROW.findall(text)) > 64:
        problems.append("holds a look-up table")
    if PHOTO_PRESET.search(text):
        problems.append("holds a photo preset")
    for number, line in enumerate(text.splitlines(), 1):
        if DRIVE_PATH.search(line) or USER_FOLDER.search(line):
            problems.append(f"line {number} holds a path of one PC")
        if names and has_private_name(line, names):
            problems.append(f"line {number} holds a private name")
    if names and not problems and has_private_name(text, names):
        problems.append("holds a private name across lines")
    return problems


def check_tree(staged):
    names = private_names()
    if staged:
        listing = git("diff", "--cached", "--name-only", "--diff-filter=ACMR", "-z")
    else:
        listing = git("ls-files", "-z")
    bad = 0
    paths = [p for p in listing.decode("utf-8").split("\0") if p]
    for path in paths:
        for problem in check_file(path, git("show", f":{path}"), names):
            print(f"guard: {path}: {problem}")
            bad += 1
    if names is None:
        print("guard: no list of private names on this PC, so names were not checked.")
    print(f"guard: {len(paths)} files checked, {bad} problems.")
    return bad


def check_message(path):
    with open(path, encoding="utf-8") as file:
        lines = [line for line in file.read().splitlines() if not line.startswith("#")]
    subject = next((line for line in lines if line.strip()), "")
    if subject.startswith("Merge "):
        return 0
    bad = []
    if not SUBJECT.match(subject):
        bad.append("the first line must look like: fix(filter): hide the overlay after a reset")
    if len(subject) > 72:
        bad.append("the first line is longer than 72 characters")
    text = "\n".join(lines)
    if DRIVE_PATH.search(text) or USER_FOLDER.search(text):
        bad.append("the message holds a path of one PC")
    names = private_names()
    if names and has_private_name(text, names):
        bad.append("the message holds a private name")
    for problem in bad:
        print(f"guard: {problem}")
    return len(bad)


def unpacked(name, data, depth=0):
    """The data itself and everything compressed inside it."""
    yield name, data
    if depth > 3:
        return
    if data[:4] == b"PK\x03\x04":
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            for entry in archive.namelist():
                yield entry, entry.encode("utf-8")
                yield from unpacked(entry, archive.read(entry), depth + 1)
    elif data[:2] == b"\x1f\x8b":
        yield from unpacked(name, gzip.decompress(data), depth + 1)
    else:
        for start in re.finditer(rb"\x78[\x01\x9c\xda]", data):
            try:
                inner = zlib.decompressobj().decompress(data[start.start():], 64 * MAX_BYTES)
            except zlib.error:
                continue
            if len(inner) > 64:
                yield name, inner


def release_texts(data):
    """Readable text in a binary, as 8-bit and as both alignments of UTF-16."""
    yield b"\n".join(re.findall(rb"[\x20-\x7e\x80-\xff]{3,}", data)).decode("utf-8", "replace")
    for shift in (0, 1):
        wide = re.findall(rb"(?:[\x20-\x7e]\x00){3,}", data[shift:])
        yield b"\n".join(part[::2] for part in wide).decode("latin-1")


def without_noise(data):
    """The file without the places that hold short words by chance: machine code and address tables,
    compressed cabinets, the tables of filters, and the table of font languages ("CPP bzk") in the library that draws text."""
    clean = bytearray(re.sub(rb"(?<=\0)[A-Z]{3} [a-z]{2,3}(?=\0)", lambda m: bytes(len(m[0])), data))
    pe = struct.unpack_from("<I", data, 60)[0] if data[:2] == b"MZ" and len(data) > 64 else 0
    if pe and data[pe : pe + 4] == b"PE\0\0":
        count, extra = struct.unpack_from("<H12xH", data, pe + 6)
        for i in range(count):
            section = pe + 24 + extra + i * 40
            if data[section : section + 8].rstrip(b"\0") not in (b".rdata", b".data", b".rsrc"):
                size, start = struct.unpack_from("<II", data, section + 16)
                clean[start : start + size] = bytes(len(clean[start : start + size]))
    for found in re.finditer(rb"MSCF\0\0\0\0", data):
        size = struct.unpack_from("<I", data, found.start() + 8)[0]
        part = slice(found.start(), found.start() + size)
        clean[part] = bytes(len(clean[part]))
    for start, end in filter_tables(data):
        clean[start:end] = bytes(end - start)
    return bytes(clean)


def filter_tables(data):
    """Where the numbers of built-in filters are. Their list of names and texts is not left out."""
    magic = b"SLPACK1\n"
    for found in re.finditer(re.escape(magic), data):
        start = found.end() + 4
        size = int.from_bytes(data[found.end() : start], "little")
        try:
            count = len(json.loads(data[start : start + size]))
        except (ValueError, TypeError):
            continue
        yield start + size, min(len(data), start + size + count * 33**3 * 6)


def check_release(paths):
    sealed = b""
    if paths[0] == "--sealed":
        with open(paths[1], "rb") as file:
            sealed = file.read()
        paths = paths[2:]
    names = private_names()
    if names is None:
        sys.exit("guard: a release needs the list of private names. Nothing was checked.")
    # Names of up to four letters are only looked for where text can be
    long_names = [n for n in names if len("".join(n)) > 4]
    files = []
    for path in paths:
        if os.path.isdir(path):
            files += [os.path.join(d, f) for d, _, fs in os.walk(path) for f in fs]
        else:
            files.append(path)
    if not files:
        sys.exit("guard: no files to check.")
    bad = 0
    for path in files:
        with open(path, "rb") as file:
            data = file.read()
        hits = set()
        if has_private_name(os.path.basename(path), names, whole_words=False):
            hits.add("the file name holds a private name")
        for part, inner in unpacked(os.path.basename(path), data):
            # Encrypted bytes hold every short word by chance. Their plain file is checked instead.
            bare = inner.replace(sealed, bytes(len(sealed))) if sealed else inner
            quiet = [(t, names) for t in release_texts(without_noise(bare))]
            for text, wanted in quiet + [(t, long_names) for t in release_texts(inner)]:
                if any(has_private_name(line, wanted, whole_words=False) for line in text.split("\n")):
                    hits.add(f"{part} holds a private name")
                if USER_FOLDER.search(text):
                    hits.add(f"{part} holds a path of this PC")
        for hit in sorted(hits):
            print(f"guard: {os.path.basename(path)}: {hit}")
        bad += len(hits)
    print(f"guard: {len(files)} release files checked, {bad} problems.")
    return bad


def check_hidden(pack, paths):
    """The filters inside a release are locked. Looks for their list, names and numbers in plain form."""
    with open(pack, "rb") as file:
        plain = file.read()
    spans = list(filter_tables(plain))
    if len(spans) != 1:
        sys.exit("guard: this is not a filter pack.")
    start, end = spans[0]
    size = 33**3 * 6
    items = json.loads(plain[12:start])
    secrets = {"the mark of a plain pack": plain[:8]}
    for i, item in enumerate(items):
        for key in ("name", "about"):
            secrets[f"{key} {i + 1}"] = item[key].encode("utf-8")
        # Places spread over the whole table, without the even ones at black and white
        for part in range(1, 40):
            at = start + i * size + part * (size // 40)
            secrets[f"numbers {i + 1}.{part}"] = plain[at : at + 24]
    files = []
    for path in paths:
        if os.path.isdir(path):
            files += [os.path.join(d, f) for d, _, fs in os.walk(path) for f in fs]
        else:
            files.append(path)
    bad = 0
    for path in files:
        with open(path, "rb") as file:
            data = file.read()
        found = [what for what, secret in secrets.items() if len(secret) > 3 and secret in data]
        if found:
            print(f"guard: {os.path.basename(path)}: {len(found)} parts of the pack are readable")
        bad += len(found)
    print(f"guard: {len(secrets)} parts of {len(items)} filters looked for in {len(files)} files, {bad} found.")
    return bad


def main():
    what = sys.argv[1] if len(sys.argv) > 1 else ""
    if what in ("staged", "all"):
        bad = check_tree(what == "staged")
    elif what == "message" and len(sys.argv) == 3:
        bad = check_message(sys.argv[2])
    elif what == "release" and len(sys.argv) > 2:
        bad = check_release(sys.argv[2:])
    elif what == "hidden" and len(sys.argv) > 3:
        bad = check_hidden(sys.argv[2], sys.argv[3:])
    else:
        sys.exit(__doc__)
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
