from datetime import date
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from release import changelog_entry, next_version, version_key


class ReleaseVersionTests(unittest.TestCase):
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

    def test_prepare_and_duplicate_tag(self):
        script = Path(__file__).resolve().with_name("release.py")
        with TemporaryDirectory() as temp:
            root = Path(temp)

            def run(*args, check=True):
                return subprocess.run(args, cwd=root, check=check, text=True, capture_output=True)

            (root / "Cargo.toml").write_text('[package]\nname = "aethergate"\nversion = "1.1.0-beta.1"\n')
            (root / "Cargo.lock").write_text(
                'version = 4\n\n[[package]]\nname = "aethergate"\nversion = "1.1.0-beta.1"\n'
                '\n[[package]]\nname = "other"\nversion = "1.1.0-beta.1"\n'
            )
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
            self.assertIn("## [1.0.0]", (root / "CHANGELOG.md").read_text())


if __name__ == "__main__":
    unittest.main()
