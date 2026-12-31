from contextlib import redirect_stderr
from datetime import date
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import tomllib
import unittest

from release import (
    MANIFEST, PLATFORMS, assemble, changelog_entry, checksum_lines, next_version, normalize_github_url,
    release_assets, verify_release, version_key, write_partial_sums,
)


def write_workspace(root, version):
    (root / "Cargo.toml").write_text(
        '[workspace]\nmembers = ["crates/core", "apps/gpui", "apps/qml"]\n'
        f'[workspace.package]\nversion = "{version}"\n'
    )
    lock = "version = 4\n"
    for member, name in (
        ("crates/core", "aethergate-core"), ("apps/gpui", "aethergate"), ("apps/qml", "aethergate-qml"),
    ):
        directory = root / member
        directory.mkdir(parents=True)
        (directory / "Cargo.toml").write_text(
            f'[package]\nname = "{name}"\nversion.workspace = true\n'
        )
        lock += f'\n[[package]]\nname = "{name}"\nversion = "{version}"\n'
    lock += f'\n[[package]]\nname = "other"\nversion = "{version}"\n'
    (root / "Cargo.lock").write_text(lock)


class ReleaseVersionTests(unittest.TestCase):
    def test_check_rejects_stale_core_version(self):
        script = Path(__file__).resolve().with_name("release.py")
        with TemporaryDirectory() as temp:
            root = Path(temp)
            write_workspace(root, "1.0.0")
            lock = root / "Cargo.lock"
            lock.write_text(lock.read_text().replace("1.0.0", "0.9.0", 1))
            result = subprocess.run(("python3", str(script), "check"), cwd=root, text=True, capture_output=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("Cargo.lock does not match", result.stderr)

    def test_version_transitions(self):
        cases = [
            ("0.2.1", "patch", "stable", "0.2.2"),
            ("0.2.1", "minor", "beta", "0.3.0-beta.1"),
            ("0.2.1", "major", "rc", "1.0.0-rc.1"),
            ("0.3.0-beta.9", "patch", "beta", "0.3.0-beta.10"),
            ("0.3.0-beta.10", "patch", "rc", "0.3.0-rc.1"),
            ("0.3.0-rc.1", "patch", "rc", "0.3.0-rc.2"),
            ("0.3.0-beta.1", "patch", "stable", "0.3.0"),
            ("0.3.0-rc.2", "patch", "stable", "0.3.0"),
            ("0.3.0-rc.2", "minor", "beta", "0.4.0-beta.1"),
            ("0.3.0-rc.2", "major", "stable", "1.0.0"),
        ]
        for current, bump, channel, expected in cases:
            with self.subTest(current=current, bump=bump, channel=channel):
                self.assertEqual(next_version(current, bump, channel), expected)
                self.assertLess(version_key(current), version_key(expected))

    def test_invalid_versions_and_downgrade(self):
        for invalid in ("01.0.0", "1.0", "1.0.0-beta.01", "1.0.0-rc.0"):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                version_key(invalid)
        with self.assertRaises(ValueError):
            next_version("1.0.0-rc.1", "patch", "beta")

    def test_changelog_classification(self):
        entry = changelog_entry(
            "1.0.0", [
                "feat: Support setup", "perf!: Update startup", "fix: Save settings",
                "security: Restrict downloads", "remove: Remove obsolete setting",
                "ci: Secret internal detail", "fix(deps): Internal dependency change",
            ],
            "Public notes", date(2026, 12, 7),
        )
        for heading, title in (
            ("Added", "Support setup"), ("Changed", "**Breaking:** Update startup"),
            ("Fixed", "Save settings"), ("Security", "Restrict downloads"),
            ("Removed", "Remove obsolete setting"),
        ):
            self.assertIn(f"### {heading}\n\n- {title}", entry)
        self.assertIn("Public notes", entry)
        self.assertNotIn("Internal dependency", entry)
        self.assertNotIn("Secret internal", entry)

    def test_notes_with_sections_replace_the_commit_list(self):
        entry = changelog_entry(
            "1.0.0", ["feat: Support setup"], "Summary.\n\n### Added\n\n- Sign out", date(2026, 12, 31),
        )
        self.assertTrue(entry.startswith("## [1.0.0] - 2026-12-31\n\nSummary.\n\n### Added\n\n- Sign out"))
        self.assertNotIn("Support setup", entry)

    def test_prepare_and_duplicate_tag(self):
        script = Path(__file__).resolve().with_name("release.py")
        with TemporaryDirectory() as temp:
            root = Path(temp)

            def run(*args, check=True):
                return subprocess.run(args, cwd=root, check=check, text=True, capture_output=True)

            write_workspace(root, "1.1.0-beta.1")
            (root / "CHANGELOG.md").write_text("# Changelog\n\n## [1.0.0]\n")
            run("git", "init")
            run("git", "add", ".")
            commit = ("git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid", "commit")
            run(*commit, "-m", "Initial")
            run("git", "tag", "v1.0.0")
            run(*commit, "--allow-empty", "-m", "feat: Add beta feature")
            run("git", "tag", "v1.1.0-beta.1")
            run(*commit, "--allow-empty", "-m", "fix: Polish release")
            prepare = ("python3", str(script), "prepare", "patch", "stable", "--notes-file", "notes.md")
            run("git", "tag", "1.1.0")
            duplicate = run(*prepare, check=False)
            self.assertNotEqual(duplicate.returncode, 0)
            self.assertIn("tag already exists", duplicate.stderr)
            run("git", "tag", "-d", "1.1.0")
            self.assertEqual(run(*prepare).stdout.strip(), "1.1.0")
            self.assertEqual(run("python3", str(script), "check").stdout.strip(), "1.1.0")
            self.assertIn('name = "other"\nversion = "1.1.0-beta.1"', (root / "Cargo.lock").read_text())
            notes = (root / "notes.md").read_text()
            self.assertIn("Add beta feature", notes)
            self.assertIn("Polish release", notes)
            self.assertIn("- **Linux:** `Aethergate-1.1.0-x86_64.AppImage`, `aethergate_1.1.0-1_amd64.deb`", notes)
            self.assertIn("- **Windows:** `Aethergate-1.1.0-windows-x86_64.exe`\n", notes)
            self.assertNotIn("### Downloads", (root / "CHANGELOG.md").read_text())
            self.assertIn("compare/v1.0.0...v1.1.0", notes)
            self.assertIn("## [1.0.0]", (root / "CHANGELOG.md").read_text())

    def test_ordinary_commit_fallback_and_omits_empty_sections(self):
        entry = changelog_entry(
            "0.4.0",
            [
                "Support custom artwork rotation",
                "Improve Wayland window sizing",
                "Codex/cinematic launcher (#3)",
                "Resolve crash when opening settings",
                "Fix clippy warnings",
                "Update GitHub Actions workflow",
                "Add unit tests for config",
                "Bump gpui from 0.2.1 to 0.2.2",
                "Release Aethergate 0.3.0",
                "Merge pull request #12 from Sirphh/theme-updates",
            ],
            "",
            date(2026, 12, 7),
            previous="v0.3.0",
            repo_url="https://github.com/Sirphh/Final-Fantasy-14-Launcher",
        )
        self.assertIn("### Added\n\n- Support custom artwork rotation", entry)
        self.assertIn("### Changed\n\n- Improve Wayland window sizing\n- Codex/cinematic launcher (#3)", entry)
        self.assertIn("### Fixed\n\n- Resolve crash when opening settings", entry)
        self.assertNotIn("### Security", entry)
        self.assertNotIn("### Removed", entry)
        self.assertNotIn("- None.", entry)
        for internal in ("clippy", "GitHub Actions", "unit tests", "Bump gpui", "Release Aethergate", "Merge pull request"):
            self.assertNotIn(internal, entry)
        self.assertIn(
            "**Full changelog:** [v0.3.0...v0.4.0](https://github.com/Sirphh/Final-Fantasy-14-Launcher/compare/v0.3.0...v0.4.0)",
            entry,
        )
        self.assertEqual(
            normalize_github_url("git@github.com:Sirphh/Final-Fantasy-14-Launcher.git"),
            "https://github.com/Sirphh/Final-Fantasy-14-Launcher",
        )
        self.assertEqual(
            normalize_github_url("https://github.com/Sirphh/Final-Fantasy-14-Launcher.git"),
            "https://github.com/Sirphh/Final-Fantasy-14-Launcher",
        )

    def test_v0_2_1_to_v0_3_0_commit_regression(self):
        commits = [
            "chore(release): v0.3.0",
            "Handle companion disconnects during cancellation",
            "Add guided setup, updates and automated releases",
            "Add launcher themes and responsive Home controls",
        ]
        stderr = io.StringIO()
        with redirect_stderr(stderr):
            entry = changelog_entry(
                "0.3.0",
                commits,
                "Release highlights.",
                date(2026, 12, 7),
                previous="v0.2.1",
                repo_url="https://github.com/Sirphh/Final-Fantasy-14-Launcher",
            )
        self.assertEqual(stderr.getvalue(), "")
        self.assertIn("Release highlights.", entry)
        self.assertIn(
            "### Added\n\n"
            "- Add guided setup, updates and automated releases\n"
            "- Add launcher themes and responsive Home controls",
            entry,
        )
        self.assertIn(
            "### Fixed\n\n- Handle companion disconnects during cancellation",
            entry,
        )
        for empty in ("### Changed", "### Security", "### Removed", "- None.", "chore(release)"):
            self.assertNotIn(empty, entry)
        self.assertIn(
            "**Full changelog:** [v0.2.1...v0.3.0](https://github.com/Sirphh/Final-Fantasy-14-Launcher/compare/v0.2.1...v0.3.0)",
            entry,
        )

    def test_warns_when_no_meaningful_changes_detected(self):
        stderr = io.StringIO()
        with redirect_stderr(stderr):
            entry = changelog_entry(
                "0.3.1",
                ["ci: Refresh workflow cache", "Release Aethergate 0.3.0"],
                "",
                date(2026, 12, 7),
                previous="v0.3.0",
            )
        self.assertIn("Warning: no meaningful changes detected", stderr.getvalue())
        self.assertNotIn("- None.", entry)
        self.assertNotIn("### Added", entry)
        self.assertIn("compare/v0.3.0...v0.3.1", entry)

        stderr = io.StringIO()
        with redirect_stderr(stderr):
            manual = changelog_entry("0.3.1", ["ci: Refresh workflow cache"], "Manual note.", date(2026, 12, 7))
        self.assertEqual(stderr.getvalue(), "")
        self.assertIn("Manual note.", manual)

        script = Path(__file__).resolve().with_name("release.py")
        with TemporaryDirectory() as temp:
            root = Path(temp)

            def run(*args):
                return subprocess.run(args, cwd=root, check=True, text=True, capture_output=True)

            write_workspace(root, "0.3.0")
            (root / "CHANGELOG.md").write_text("# Changelog\n\n## [0.3.0]\n")
            run("git", "init")
            run("git", "remote", "add", "origin", "git@github.com:example/aethergate.git")
            run("git", "add", ".")
            commit = ("git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid", "commit")
            run(*commit, "-m", "Initial")
            run("git", "tag", "v0.3.0")
            run(*commit, "--allow-empty", "-m", "ci: Update workflow cache")
            prepared = run("python3", str(script), "prepare", "patch", "stable", "--notes-file", "notes.md")
            self.assertEqual(prepared.stdout.strip(), "0.3.1")
            self.assertIn("Warning: no meaningful changes detected", prepared.stderr)
            self.assertIn("https://github.com/example/aethergate/compare/v0.3.0...v0.3.1", (root / "notes.md").read_text())


def build_packages(root, version):
    """What both build jobs upload."""
    for platform in PLATFORMS:
        with TemporaryDirectory() as temp:
            job = Path(temp)
            for name in release_assets(version, platform):
                (job / name).write_text(f"{name} contents")
            write_partial_sums(job, version, platform)
            for path in job.iterdir():
                (root / path.name).write_bytes(path.read_bytes())


class ReleaseAssetTests(unittest.TestCase):
    def test_published_names_stay_compatible_with_installed_updaters(self):
        # Released launchers only recognize these four names.
        self.assertEqual(
            release_assets("0.5.0"),
            [
                "Aethergate-0.5.0-x86_64.AppImage", "aethergate_0.5.0-1_amd64.deb",
                "aethergate-0.5.0-1.x86_64.rpm", "Aethergate-0.5.0-windows-x86_64.exe",
            ],
        )
        self.assertEqual(set(tomllib.loads(MANIFEST.read_text())), set(PLATFORMS))
        with self.assertRaises(ValueError):
            release_assets("0.5")

    def test_assembles_one_checksum_file_for_both_platforms(self):
        with TemporaryDirectory() as temp:
            root = Path(temp)
            build_packages(root, "1.2.3")
            assemble(root, "1.2.3")
            verify_release(root, "1.2.3")
            names = release_assets("1.2.3")
            self.assertEqual({path.name for path in root.iterdir()}, {*names, "SHA256SUMS"})
            expected = [f"{hashlib.sha256((root / n).read_bytes()).hexdigest()}  {n}" for n in names]
            self.assertEqual((root / "SHA256SUMS").read_text().splitlines(), expected)
            (root / names[0]).write_text("changed after assembly")
            with self.assertRaisesRegex(ValueError, "does not match"):
                verify_release(root, "1.2.3")

    def test_incomplete_or_altered_builds_never_become_a_release(self):
        image, windows = release_assets("1.2.3")[0], release_assets("1.2.3", "windows")[0]

        def drop_job(root):
            for name in (windows, "SHA256SUMS.windows"):
                (root / name).unlink()

        def leftover(root):
            (root / "Aethergate-1.2.2-x86_64.AppImage").write_text("old")

        for change, message in (
            (drop_job, f"missing {windows}"),
            (lambda root: (root / image).unlink(), f"missing {image}"),
            (lambda root: (root / image).write_text(""), f"empty or irregular {image}"),
            (lambda root: (root / image).write_text("corrupt"), "differ from SHA256SUMS.linux"),
            (lambda root: (root / "SHA256SUMS.windows").unlink(), "missing SHA256SUMS.windows"),
            (leftover, "unexpected Aethergate-1.2.2-x86_64.AppImage"),
        ):
            with self.subTest(message=message), TemporaryDirectory() as temp:
                root = Path(temp)
                build_packages(root, "1.2.3")
                change(root)
                with self.assertRaisesRegex(ValueError, message):
                    assemble(root, "1.2.3")
                self.assertFalse((root / "SHA256SUMS").exists())


# Stands in for GitHub. Releases are kept in a file and tags in the local origin.
GITHUB = r'''#!/usr/bin/env python3
import hashlib, json, os, pathlib, subprocess, sys
args, state = sys.argv[1:], pathlib.Path(os.environ["RELEASES"])
releases = json.loads(state.read_text())
if args[0] == "api":
    path = next(arg for arg in args if arg.startswith("repos/"))
    method = args[args.index("--method") + 1] if "--method" in args else "GET"
    release = next((r for r in releases if f"/releases/{r['id']}" in path), None)
    if "/git/ref/tags/" in path:
        tag = "refs/tags/" + path.rsplit("/", 1)[1]
        answer = {"object": {"sha": subprocess.check_output(["git", "-C", os.environ["ORIGIN"], "rev-parse", tag], text=True).strip()}}
    elif method == "DELETE":
        releases.remove(release)
        answer = None
    elif method == "PATCH":
        release["draft"], answer = False, {"html_url": release["tag_name"]}
    else:
        answer = [release["assets"]] if release else releases
    if "--jq" in args and answer is not None:
        subprocess.run(["jq", "-r", args[args.index("--jq") + 1]], input=json.dumps(answer), text=True, check=True)
    elif answer is not None:
        print(json.dumps(answer))
elif args[:2] == ["release", "create"]:
    releases.append({"id": 1 + max((r["id"] for r in releases), default=0), "tag_name": args[2], "draft": True,
                     "author": {"login": "github-actions[bot]"}, "assets": []})
elif args[:2] == ["release", "upload"]:
    for file in (arg for arg in args if arg.startswith("./")):
        data = pathlib.Path(file).read_bytes()
        releases[-1]["assets"].append({"name": file[2:], "state": "uploaded", "digest": "sha256:" + hashlib.sha256(data).hexdigest()})
        if "FAIL_UPLOAD" in os.environ:
            state.write_text(json.dumps(releases))
            sys.exit("HTTP 502: Bad Gateway")
state.write_text(json.dumps(releases))
'''


class PublishTests(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = root = Path(temp.name)
        for name in ("bin", "temp/release-source", "temp/aethergate/packages", "home"):
            (root / name).mkdir(parents=True)
        (root / "bin/gh").write_text(GITHUB)
        (root / "bin/gh").chmod(0o755)
        self.env = {
            "PATH": f"{root / 'bin'}:{os.environ['PATH']}", "HOME": str(root / "home"), "GIT_CONFIG_NOSYSTEM": "1",
            "GITHUB_REPOSITORY": "example/aethergate", "RUNNER_TEMP": str(root / "temp"),
            "ORIGIN": str(root / "origin"), "RELEASES": str(root / "releases.json"),
        }
        self.releases([])
        self.seed = seed = root / "seed"
        seed.mkdir()
        write_workspace(seed, "1.0.0")
        scripts = Path(__file__).resolve().parent
        for source in (MANIFEST, scripts / "release.py", scripts / "publish.sh"):
            target = seed / source.relative_to(scripts.parents[1])
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(source.read_bytes())
        (seed / "CHANGELOG.md").write_text("# Changelog\n")
        self.run_in(seed, "git", "init", "-b", "main")
        self.run_in(seed, "git", "init", "--bare", "-b", "main", self.env["ORIGIN"])
        self.run_in(seed, "git", "remote", "add", "origin", self.env["ORIGIN"])
        self.run_in(seed, "git", "add", ".")
        self.env["GITHUB_SHA"] = self.commit("feat: Start")
        self.run_in(seed, "git", "push", "origin", "main")

        # What the prepare and assemble jobs hand over.
        source = root / "temp/release-source"
        self.env["VERSION"] = version = self.run_in(
            seed, "python3", ".github/scripts/release.py", "prepare", "patch", "stable",
            "--notes-file", str(source / "notes.md"),
        ).stdout.strip()
        self.env["CANDIDATE"] = self.commit(f"chore(release): v{version}")
        self.run_in(seed, "git", "bundle", "create", str(source / "candidate.bundle"), "HEAD", f"^{self.env['GITHUB_SHA']}")
        self.packages = root / "temp/aethergate/packages"
        build_packages(self.packages, version)
        assemble(self.packages, version)
        self.env["SUMS_SHA256"] = hashlib.sha256((self.packages / "SHA256SUMS").read_bytes()).hexdigest()

    def run_in(self, directory, *args, check=True, **env):
        result = subprocess.run(args, cwd=directory, env=self.env | env, text=True, capture_output=True)
        if check and result.returncode:
            self.fail(f"{args}: {result.stdout}{result.stderr}")
        return result

    def commit(self, message):
        user = ("-c", "user.name=Test", "-c", "user.email=test@example.invalid")
        self.run_in(self.seed, "git", *user, "commit", "-am", message)
        return self.run_in(self.seed, "git", "rev-parse", "HEAD").stdout.strip()

    def releases(self, releases=None):
        path = self.root / "releases.json"
        if releases is not None:
            path.write_text(json.dumps(releases))
        return json.loads(path.read_text())

    def job(self, **env):
        """Run the publish job in a fresh checkout. Returns the step that failed and its output."""
        with TemporaryDirectory(dir=self.root) as checkout:
            self.run_in(checkout, "git", "clone", self.env["ORIGIN"], ".")
            self.run_in(checkout, "git", "checkout", self.env["GITHUB_SHA"])
            for step in ("push", "publish"):
                result = self.run_in(checkout, "bash", ".github/scripts/publish.sh", step, check=False, **env)
                if result.returncode:
                    return step, result.stdout + result.stderr
        return None, ""

    def origin(self, ref):
        return self.run_in(self.env["ORIGIN"], "git", "rev-parse", "--verify", ref, check=False).stdout.strip()

    def test_a_failed_attempt_can_be_repeated(self):
        step, output = self.job(FAIL_UPLOAD="1")
        self.assertEqual(step, "publish", output)
        self.assertEqual([(r["draft"], len(r["assets"])) for r in self.releases()], [(True, 1)])

        self.assertEqual(self.job(), (None, ""))
        (release,) = self.releases()
        self.assertFalse(release["draft"])
        names = [*release_assets(self.env["VERSION"]), "SHA256SUMS"]
        self.assertEqual({asset["name"] for asset in release["assets"]}, set(names))
        for ref in ("refs/heads/main", "refs/tags/v1.0.1"):
            self.assertEqual(self.origin(ref), self.env["CANDIDATE"])

        # A finished release is never replaced.
        step, output = self.job()
        self.assertEqual(step, "push")
        self.assertIn("already exists", output)
        self.assertEqual(self.releases(), [release])

    def test_nothing_is_pushed_over_other_work(self):
        own = {"id": 7, "tag_name": "v1.0.1", "draft": True, "author": {"login": "maintainer"}, "assets": []}
        self.releases([own])
        step, output = self.job()
        self.assertEqual((step, self.releases()), ("push", [own]))
        self.assertIn("already exists", output)

        # A swapped package is refused even if its checksum was replaced as well.
        self.releases([])
        names = release_assets(self.env["VERSION"])
        (self.packages / names[0]).write_text("swapped after assembly")
        (self.packages / "SHA256SUMS").write_text(checksum_lines(self.packages, names))
        self.assertEqual(self.job()[0], "push")
        self.assertEqual((self.origin("refs/tags/v1.0.1"), self.releases()), ("", []))

    def test_main_must_not_have_moved(self):
        self.run_in(self.seed, "git", "reset", "--hard", self.env["GITHUB_SHA"])
        (self.seed / "CHANGELOG.md").write_text("# Someone else's change\n")
        other = self.commit("docs: Edit")
        self.run_in(self.seed, "git", "push", "origin", "main")
        step, output = self.job()
        self.assertEqual(step, "push")
        self.assertIn("main advanced", output)
        self.assertEqual((self.origin("refs/heads/main"), self.releases()), (other, []))


if __name__ == "__main__":
    unittest.main()
