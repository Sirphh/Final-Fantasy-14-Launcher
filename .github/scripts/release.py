"""Prepare version and changelog changes without writing to a Git remote."""

import argparse
from datetime import date, datetime, timezone
from pathlib import Path
import re
import subprocess
import tomllib


VERSION = re.compile(
    r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)"
    r"(?:-(beta|rc)\.([1-9][0-9]*))?"
)
CHANNELS = ("beta", "rc", "stable")
BUMPS = ("major", "minor", "patch")
SECTIONS = {
    "feat": "Added", "perf": "Changed", "change": "Changed",
    "fix": "Fixed", "security": "Security", "remove": "Removed",
}
HEADINGS = ("Added", "Changed", "Fixed", "Security", "Removed")
CONVENTIONAL = re.compile(r"([a-z]+)(?:\(([^()]+)\))?(!)?: (.+)")
INTERNAL = {"build", "ci", "deps", "release", "test", "tests"}


def git(*args):
    return subprocess.check_output(("git", *args), text=True).strip()


def version_key(version):
    match = VERSION.fullmatch(version)
    if not match:
        raise ValueError(f"Unsupported Aethergate version: {version}")
    major, minor, patch, channel, number = match.groups()
    return int(major), int(minor), int(patch), CHANNELS.index(channel or "stable"), int(number or 0)


def next_version(current, bump, channel):
    major, minor, patch, rank, number = version_key(current)
    base = [major, minor, patch]
    if bump == "patch" and rank < CHANNELS.index("stable"):
        if CHANNELS.index(channel) < rank:
            raise ValueError("This version series has reached rc. Use minor or major to start a new beta.")
        sequence = number + 1 if CHANNELS[rank] == channel else 1
    else:
        index = BUMPS.index(bump)
        base[index:] = [base[index] + 1] + [0] * (2 - index)
        sequence = 1
    version = ".".join(map(str, base))
    return version if channel == "stable" else f"{version}-{channel}.{sequence}"


def cargo_version():
    manifest = Path("Cargo.toml")
    lock = Path("Cargo.lock")
    package = tomllib.loads(manifest.read_text())["package"]
    version = package["version"]
    version_key(version)
    entries = [
        entry for entry in tomllib.loads(lock.read_text())["package"]
        if entry["name"] == package["name"] and "source" not in entry
    ]
    if len(entries) != 1 or entries[0]["version"] != version:
        raise ValueError("Cargo.lock does not match the application version in Cargo.toml.")
    return package["name"], version


def update_cargo(name, current, candidate):
    # Preserve dependency resolutions and formatting by replacing one field per file.
    version_field = rf'(?m)^version[ \t]*=[ \t]*"{re.escape(current)}"(?=[ \t]*(?:#.*)?$)'
    updates = {}
    for filename, table in (("Cargo.toml", "[package]"), ("Cargo.lock", "[[package]]")):
        path = Path(filename)
        contents = path.read_text()
        headers = re.finditer(rf"(?ms)^{re.escape(table)}\n(.*?)(?=^\[|\Z)", contents)
        local = []
        for header in headers:
            fields = tomllib.loads(header[1])
            if fields.get("name") == name and "source" not in fields:
                local.append(header)
        if len(local) != 1:
            raise ValueError(f"Expected a single local package table in {filename}.")
        header = local[0]
        updated, replacements = re.subn(version_field, f'version = "{candidate}"', header[1])
        if replacements != 1:
            raise ValueError(f"Expected a single application version field in {filename}.")
        updates[path] = contents[:header.start(1)] + updated + contents[header.end(1):]
    for path, contents in updates.items():
        path.write_text(contents)


def release_tags():
    tags = {}
    for tag in git("tag", "--list").splitlines():
        version = tag.removeprefix("v")
        if VERSION.fullmatch(version):
            tags[tag] = version_key(version)
    return tags


def changelog_entry(version, history, notes, today: date):
    entries = {heading: [] for heading in HEADINGS}
    for subject in history:
        match = CONVENTIONAL.fullmatch(subject)
        if not match:
            continue
        kind, scope, breaking, title = match.groups()
        if scope in INTERNAL or kind in INTERNAL:
            continue
        category = SECTIONS.get(kind) or ("Changed" if breaking else None)
        if category:
            title = f"**Breaking:** {title}" if breaking else title
            if title not in entries[category]:
                entries[category].append(title)
    lines = [f"## [{version}] - {today.isoformat()}"]
    if notes.strip():
        lines.extend(("", notes.strip()))
    for heading, titles in entries.items():
        lines.extend(("", f"### {heading}", ""))
        lines.extend(f"- {title}" for title in titles)
        if not titles:
            lines.append("- None.")
    return "\n".join(lines) + "\n"


def prepare(bump, channel, notes, notes_file):
    name, current = cargo_version()
    candidate = next_version(current, bump, channel)
    tags = release_tags()
    if version_key(candidate) in tags.values():
        raise ValueError(f"A tag already exists for {candidate}.")
    if any(key > version_key(current) for key in tags.values()):
        raise ValueError("A release tag is newer than Cargo.toml. Reconcile the repository before releasing.")

    reachable = set(git("tag", "--merged", "HEAD").splitlines())
    previous = max(
        (tag for tag in reachable & tags.keys()
         if channel != "stable" or tags[tag][3] == CHANNELS.index("stable")),
        key=lambda tag: (tags[tag], tag),
        default=None,
    )
    history_range = f"refs/tags/{previous}..HEAD" if previous else "HEAD"
    entry = changelog_entry(
        candidate, git("log", "--no-merges", "--format=%s", history_range).splitlines(),
        notes, datetime.now(timezone.utc).date(),
    )
    changelog = Path("CHANGELOG.md")
    contents = changelog.read_text()
    intro, heading, history = contents.partition("\n## ")
    if re.search(rf"^## \[{re.escape(candidate)}\]", contents, re.M):
        raise ValueError(f"The changelog already contains {candidate}.")
    update_cargo(name, current, candidate)
    cargo_version()
    previous_entries = heading + history if heading else ""
    changelog.write_text(intro.rstrip() + "\n\n" + entry + previous_entries)
    notes_file.write_text(entry)
    return candidate


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("check")
    prepare_parser = commands.add_parser("prepare")
    prepare_parser.add_argument("bump", choices=BUMPS)
    prepare_parser.add_argument("channel", choices=CHANNELS)
    prepare_parser.add_argument("--notes", default="")
    prepare_parser.add_argument("--notes-file", type=Path, required=True)
    args = parser.parse_args()
    try:
        if args.command == "check":
            print(cargo_version()[1])
        else:
            print(prepare(args.bump, args.channel, args.notes, args.notes_file))
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
