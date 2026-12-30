"""Prepare versions and verify release assets without writing to a Git remote."""

import argparse
from datetime import date, datetime, timezone
import hashlib
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib


VERSION = re.compile(
    r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)"
    r"(?:-(beta|rc)\.([1-9][0-9]*))?"
)
CHANNELS = ("beta", "rc", "stable")
BUMPS = ("major", "minor", "patch")
SECTIONS = {
    "feat": "Added",
    "feature": "Added",
    "add": "Added",
    "perf": "Changed",
    "change": "Changed",
    "refactor": "Changed",
    "docs": "Changed",
    "doc": "Changed",
    "style": "Changed",
    "design": "Changed",
    "improve": "Changed",
    "update": "Changed",
    "revert": "Changed",
    "fix": "Fixed",
    "bugfix": "Fixed",
    "hotfix": "Fixed",
    "security": "Security",
    "sec": "Security",
    "remove": "Removed",
    "deprecate": "Removed",
}
HEADINGS = ("Added", "Changed", "Fixed", "Security", "Removed")
CONVENTIONAL = re.compile(r"([a-z]+)(?:\(([^()]+)\))?(!)?: (.+)")
INTERNAL = {"build", "ci", "chore", "deps", "release", "test", "tests"}
MANIFEST = Path(__file__).resolve().parents[2] / "packaging/release-assets.toml"
PLATFORMS = ("linux", "windows")
SUMS = "SHA256SUMS"
DEFAULT_REPO_URL = "https://github.com/Sirphh/Final-Fantasy-14-Launcher"

ORDINARY_INTERNAL = (
    re.compile(r"^release(?:\s+aethergate)?\s+v?\d+\.\d+\.\d+(?:[-+][0-9a-z.-]+)?$", re.I),
    re.compile(r"^(?:prepare|cut|tag|publish)\s+(?:aethergate\s+)?(?:release\s+)?v?\d+\.\d+\.\d+", re.I),
    re.compile(r"^(?:bump|set|update)\s+(?:crate\s+|package\s+)?version(?:\s+to\s+v?\d+\.\d+\.\d+.*)?$", re.I),
    re.compile(r"^merge\s+(?:pull request|branch|remote-tracking branch)\b", re.I),
    re.compile(r'^revert\s+"chore\(release\):', re.I),
    re.compile(r"^(?:add|fix|update|configure|refactor|simplify|clean\s+up|remove)\s+(?:github\s+actions|ci\b|workflows?\b)", re.I),
    re.compile(r"^(?:fix|resolve|silence|address)\s+(?:clippy|linter|lint|compiler)\s+warnings?\b", re.I),
    re.compile(r"^(?:run|apply|fix)\s+(?:cargo\s+)?(?:fmt|rustfmt|formatting)\b", re.I),
    re.compile(r"^bump\s+\S+\s+from\s+\S+\s+to\s+\S+", re.I),
    re.compile(r"^(?:update|refresh)\s+cargo\.lock\b", re.I),
    re.compile(r"^(?:add|fix|update|clean\s+up)\s+(?:unit|integration|regression)\s+tests?\b", re.I),
)

ORDINARY_SECURITY = (
    re.compile(r"^security\b", re.I),
    re.compile(
        r"\b(?:security|vulnerabilit(?:y|ies)|cve-\d+-\d+|xss|csrf|ssrf|injection|harden(?:s|ed|ing)?|sanitiz(?:e|es|ed|ing))\b",
        re.I,
    ),
)
ORDINARY_REMOVED = re.compile(
    r"^(?:remove|removes|removed|delete|deletes|deleted|drop|drops|dropped|deprecate|deprecates|deprecated|retire|retires|retired)\b",
    re.I,
)
ORDINARY_FIXED = (
    re.compile(
        r"^(?:fix|fixes|fixed|bugfix|hotfix|resolve|resolves|resolved|repair|repairs|repaired|correct|corrects|corrected|prevent|prevents|prevented|patch|patches|patched|mitigate|mitigates|mitigated|avoid|avoids|avoided|recover|recovers|recovered)\b",
        re.I,
    ),
    re.compile(
        r"^(?:handle|handles|handled|guard|guards|guarded)\b.*\b(?:disconnects?|errors?|failures?|crashes?|races?|timeouts?|panics?|hangs?|deadlocks?|broken|eof|interrupts?)\b",
        re.I,
    ),
)
ORDINARY_ADDED = re.compile(
    r"^(?:add|adds|added|support|supports|supported|introduce|introduces|introduced|implement|implements|implemented|create|creates|created|enable|enables|enabled|allow|allows|allowed|provide|provides|provided)\b",
    re.I,
)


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
    manifest = tomllib.loads(Path("Cargo.toml").read_text())
    workspace = manifest["workspace"]
    version = workspace["package"]["version"]
    version_key(version)
    names = set()
    for member in workspace["members"]:
        package = tomllib.loads((Path(member) / "Cargo.toml").read_text())["package"]
        if package["version"] != {"workspace": True} or package["name"] in names:
            raise ValueError(f"{member} must have a unique name and inherit the workspace version.")
        names.add(package["name"])
    entries = [
        entry for entry in tomllib.loads(Path("Cargo.lock").read_text())["package"]
        if entry["name"] in names and "source" not in entry
    ]
    if (not names or len(entries) != len(names) or {e["name"] for e in entries} != names
            or any(e["version"] != version for e in entries)):
        raise ValueError("Cargo.lock does not match the workspace version in Cargo.toml.")
    return names, version


def update_cargo(names, current, candidate):
    # Edit only the inherited version and the corresponding local lock entries.
    version_field = rf'(?m)^version[ \t]*=[ \t]*"{re.escape(current)}"(?=[ \t]*(?:#.*)?$)'
    updates = {}
    for filename, table in (("Cargo.toml", "[workspace.package]"), ("Cargo.lock", "[[package]]")):
        path = Path(filename)
        contents = path.read_text()
        headers = re.finditer(rf"(?ms)^{re.escape(table)}\n(.*?)(?=^\[|\Z)", contents)
        local = []
        for header in headers:
            fields = tomllib.loads(header[1])
            if filename == "Cargo.toml" or (fields.get("name") in names and "source" not in fields):
                local.append(header)
        if len(local) != (1 if filename == "Cargo.toml" else len(names)):
            raise ValueError(f"Missing or duplicate workspace entries in {filename}.")
        for header in reversed(local):
            updated, replacements = re.subn(version_field, f'version = "{candidate}"', header[1])
            if replacements != 1:
                raise ValueError(f"Expected a single version field per package in {filename}.")
            contents = contents[:header.start(1)] + updated + contents[header.end(1):]
        updates[path] = contents
    for path, contents in updates.items():
        path.write_text(contents)


def release_tags():
    tags = {}
    for tag in git("tag", "--list").splitlines():
        version = tag.removeprefix("v")
        if VERSION.fullmatch(version):
            tags[tag] = version_key(version)
    return tags


def normalize_github_url(remote: str):
    cleaned = remote.strip().rstrip("/")
    match = re.fullmatch(
        r"(?:https?://github\.com/|ssh://git@github\.com/|git@github\.com:)([^/\s]+/[^/\s]+?)(?:\.git)?",
        cleaned,
        re.I,
    )
    if match:
        return f"https://github.com/{match.group(1)}"
    return None


def github_repo_url():
    try:
        origin = git("remote", "get-url", "origin")
    except (OSError, subprocess.CalledProcessError):
        origin = ""
    if normalized := normalize_github_url(origin):
        return normalized
    repo = os.environ.get("GITHUB_REPOSITORY", "").strip()
    if re.fullmatch(r"[^/\s]+/[^/\s]+", repo):
        return f"https://github.com/{repo}"
    return DEFAULT_REPO_URL


def classify_subject(subject: str):
    cleaned = " ".join(subject.split())
    if not cleaned:
        return None
    if match := CONVENTIONAL.fullmatch(cleaned):
        kind, scope, breaking, title = match.groups()
        scopes = {part.lower() for part in re.split(r"[,/\s]+", scope) if part} if scope else set()
        if kind in INTERNAL or scopes & INTERNAL:
            return None
        category = SECTIONS.get(kind, "Changed")
        return category, (f"**Breaking:** {title}" if breaking else title)

    if any(pattern.search(cleaned) for pattern in ORDINARY_INTERNAL):
        return None
    if any(pattern.search(cleaned) for pattern in ORDINARY_SECURITY):
        return "Security", cleaned
    if ORDINARY_REMOVED.search(cleaned):
        return "Removed", cleaned
    if any(pattern.search(cleaned) for pattern in ORDINARY_FIXED):
        return "Fixed", cleaned
    if ORDINARY_ADDED.search(cleaned):
        return "Added", cleaned
    return "Changed", cleaned


def changelog_entry(version, history, notes, today: date, previous=None, repo_url=None):
    entries = {heading: [] for heading in HEADINGS}
    for subject in history:
        classified = classify_subject(subject)
        if not classified:
            continue
        category, title = classified
        if title not in entries[category]:
            entries[category].append(title)
    if not any(entries.values()) and not notes.strip():
        print(f"Warning: no meaningful changes detected for {version}.", file=sys.stderr)
    lines = [f"## [{version}] - {today.isoformat()}"]
    if notes.strip():
        lines.extend(("", notes.strip()))
    for heading, titles in entries.items():
        if not titles:
            continue
        lines.extend(("", f"### {heading}", ""))
        lines.extend(f"- {title}" for title in titles)
    if previous:
        base = (repo_url or DEFAULT_REPO_URL).rstrip("/")
        lines.extend(("", f"**Full changelog:** [{previous}...v{version}]({base}/compare/{previous}...v{version})"))
    return "\n".join(lines) + "\n"


def prepare(bump, channel, notes, notes_file):
    names, current = cargo_version()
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
        previous=previous, repo_url=github_repo_url(),
    )
    changelog = Path("CHANGELOG.md")
    contents = changelog.read_text()
    intro, heading, history = contents.partition("\n## ")
    if re.search(rf"^## \[{re.escape(candidate)}\]", contents, re.M):
        raise ValueError(f"The changelog already contains {candidate}.")
    update_cargo(names, current, candidate)
    cargo_version()
    previous_entries = heading + history if heading else ""
    changelog.write_text(intro.rstrip() + "\n\n" + entry + previous_entries)
    notes_file.write_text(entry + download_notes(candidate))
    return candidate


def release_assets(version, frontend=None, platform=None):
    """Return the names the updater looks for, in the order they are published."""
    version_key(version)
    manifest = tomllib.loads(MANIFEST.read_text())
    names = [
        name.replace("{version}", version)
        for key, entry in manifest.items() if frontend in (None, key)
        for group in PLATFORMS if platform in (None, group)
        for name in entry.get(group, [])
    ]
    if not names or len(set(names)) != len(names):
        raise ValueError(f"No unique release assets for {frontend or 'all'} on {platform or 'all'}.")
    return names


def download_notes(version):
    lines = ["", "### Downloads", ""]
    for key, entry in tomllib.loads(MANIFEST.read_text()).items():
        assets = ", ".join(f"`{name}`" for name in release_assets(version, key))
        lines.append(f"- **{entry['title']}** ({entry['status']}): {assets}")
    lines.extend(("", f"Verify downloads against `{SUMS}`.", ""))
    return "\n".join(lines)


def require_files(directory, expected):
    """Reject missing, empty and unexpected files instead of publishing a partial set."""
    found = {path.name for path in directory.iterdir()}
    problems = [f"missing {name}" for name in sorted(set(expected) - found)]
    problems += [f"unexpected {name}" for name in sorted(found - set(expected))]
    problems += [
        f"empty or irregular {name}" for name in sorted(found & set(expected))
        if (directory / name).is_symlink() or not (directory / name).is_file()
        or not (directory / name).stat().st_size
    ]
    if problems:
        raise ValueError(f"Incomplete release assets in {directory}: {', '.join(problems)}.")


def checksum_lines(directory, names):
    lines = []
    for name in names:
        with (directory / name).open("rb") as file:
            lines.append(f"{hashlib.file_digest(file, 'sha256').hexdigest()}  {name}\n")
    return "".join(lines)


def write_sums(path, contents):
    path.write_text(contents, encoding="ascii", newline="\n")


def write_partial_sums(directory, version, frontend, platform):
    """Record one build job's packages. The name cannot be mistaken for the public file."""
    names = release_assets(version, frontend, platform)
    require_files(directory, names)
    write_sums(directory / f"{SUMS}.{frontend}-{platform}", checksum_lines(directory, names))


def assemble(directory, version):
    """Replace every build job's checksums with the single file the updater reads."""
    partial = {}
    for frontend, entry in tomllib.loads(MANIFEST.read_text()).items():
        for platform in PLATFORMS:
            if platform in entry:
                partial[f"{SUMS}.{frontend}-{platform}"] = release_assets(version, frontend, platform)
    names = release_assets(version)
    require_files(directory, [*names, *partial])
    for sums, group in partial.items():
        if (directory / sums).read_text(encoding="ascii") != checksum_lines(directory, group):
            raise ValueError(f"The packages differ from {sums}, written when they were built.")
    write_sums(directory / SUMS, checksum_lines(directory, names))
    for sums in partial:
        (directory / sums).unlink()
    verify_release(directory, version)


def verify_release(directory, version):
    names = release_assets(version)
    require_files(directory, [*names, SUMS])
    if (directory / SUMS).read_text(encoding="ascii") != checksum_lines(directory, names):
        raise ValueError(f"{SUMS} does not match the release assets.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("check")
    prepare_parser = commands.add_parser("prepare")
    prepare_parser.add_argument("bump", choices=BUMPS)
    prepare_parser.add_argument("channel", choices=CHANNELS)
    prepare_parser.add_argument("--notes", default="")
    prepare_parser.add_argument("--notes-file", type=Path, required=True)
    for command in ("assets", "checksums", "assemble", "verify"):
        assets_parser = commands.add_parser(command)
        assets_parser.add_argument("--version", help="defaults to the version in Cargo.toml")
        if command != "assets":
            assets_parser.add_argument("directory", type=Path)
        if command == "checksums":
            assets_parser.add_argument("--frontend", required=True)
            assets_parser.add_argument("--platform", choices=PLATFORMS, required=True)
    args = parser.parse_args()
    try:
        if args.command == "check":
            print(cargo_version()[1])
        elif args.command == "prepare":
            print(prepare(args.bump, args.channel, args.notes, args.notes_file))
        else:
            version = args.version or cargo_version()[1]
            if args.command == "assets":
                print(*release_assets(version), SUMS, sep="\n")
            elif args.command == "checksums":
                write_partial_sums(args.directory, version, args.frontend, args.platform)
            elif args.command == "assemble":
                assemble(args.directory, version)
            else:
                verify_release(args.directory, version)
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
