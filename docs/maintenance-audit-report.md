# Maintenance audit report

This report covers the security, size, performance and stability work of December 31, 2026. It was done on the branch `maintenance/hardening-overhaul`, which starts at `fac114b`, the state of `main` after the release of 1.0.0. It was merged into `main` afterwards, for the release of 1.0.1. The text describes the state before that, except where it says otherwise.

"Before" means commit `2245e26`. Its code is the same as in 1.0.0 except for the version number. "Now" means the end of this branch. Both were built with the same recipe in the same containers. Sizes are in bytes or decimal megabytes, memory is in MiB. All measurements come from one computer.

## Result

| | Before | Now |
| --- | --- | --- |
| AppImage, with Qt | 55.6 MB | 41.4 MB (−26%) |
| DEB | 21.7 MB | 12.8 MB (−41%) |
| RPM | 22.6 MB | 13.5 MB (−40%) |
| Memory after ten visits to the Character page, standard interface | 186 MiB | 146 MiB |
| The same in the Qt interface | 312–327 MiB | 252–256 MiB |
| Downloads at every start after the first | 2.9 MB in 23 connections | 0.3 MB in 7 connections |
| Known vulnerabilities in dependencies | 0 | 0 |
| Withdrawn crate versions | 3 | 0 |
| Automatic tests | 169 | 212 |

No critical vulnerability was found. The two most important fixes close ways in which another program or another local user could have reached a password or written files as the player. Every feature, theme, picture and platform is still there.

Three things need you:

1. **Try the branch with a real account before you release it.** No real account, game or Steam was used here. [What to test by hand](#what-to-test-by-hand) has the list.
2. **Players have to build the companion again** to get its fixes. Aethergate neither builds nor ships it.
3. **One change is visible.** The standard interface now marks **Settings** with a dot when an update is waiting, as the Qt interface already did. Drop commit `2833434` if you don't want it.

## Security

### Fixed

| Severity | Finding | Fix |
| --- | --- | --- |
| Medium | **Qt file chooser.** The launcher accepted the chosen file from any program on the session bus, even a sandboxed one. The file could be the companion that receives the password. | It listens to the desktop portal alone, at a random path (`5162422`). In a test, 200 forged answers were ignored and 300 of 300 real ones arrived. |
| Medium | **Companion.** The secret of aria2's control port was in its arguments, which every local user can read. With it, they could have made aria2 write files as the player. | aria2 reads the secret from a private file (`c349493`). |
| Medium | **Sign out** left the password in `secrets.json` if XLM had selected that store. | Signing out removes it there too (`c349493`). |
| Low | Encoding a password for the companion could leave copies of it in freed memory. | A fixed buffer that is cleared afterwards (`beb6637`). |
| Low | Closing the window during a sign-out could lose the result. The next Play then used the saved account again. | Both interfaces wait for it, and stay open if the password could not be removed (`83e036d`, `379d8e7`). |
| Low | The Qt interface saved any file as Steam, Wine or the companion, even one that can't be run. | It checks the file first, as the standard interface does (`b775f05`). |
| Low | The publish job trusted the stored release files as they were. | The job that assembles them hands over a digest that the publish job checks (`ecfd2b6`). |
| Low | The images that build the packages could change without notice. | They are pinned by digest (`09e407b`). |
| Low | With a loose `umask`, others in the player's group could swap files in the launcher's folders: settings, the companion, an update before its installation, and Qt's compiled pages. | New folders have the mode `0700`, as the XDG specification asks (`3b3a5d5`, `6e17461`). Existing ones keep theirs, except Qt's. |
| Hardening | The core contained unsafe code for system calls on Linux. | `rustix` replaces it, and the compiler forbids any new unsafe code there (`c4a6195`). |
| Hardening | News and pictures came from the first `curl` on `PATH`. | The built-in HTTPS client loads them (`70a54b9`). |
| Hardening | Nothing reported new advisories for dependencies. | A weekly workflow checks them against the rules in `deny.toml` (`21ec439`). |

### Checked and found sound

- **Credentials.** Passwords and codes never reach arguments, logs, reports or settings. They travel to the companion over an anonymous socket that checks the process on the other end. 43 malformed or hostile message sequences ended in a clean error.
- **Launcher updates.** They use HTTPS only and follow a redirect only from this repository's release page to GitHub's file server. Size and SHA-256 are checked after the download and again right before the replacement. The old file stays as a backup, and an interrupted replacement leaves a complete AppImage in place. Each installation is offered only the file of its own format, under the names in `packaging/release-assets.toml`.
- **Files.** The launcher writes settings, locks and caches with modes that only allow the player. Caches, locks and shortcuts are opened without following links. Nothing from the network becomes a path: pictures are stored under the hash of their address and characters under their number. The launcher unpacks no archives.
- **Commands.** Programs and arguments stay separate everywhere, and no shell is involved. The two exceptions are fixed scripts for the Steam bridge.
- **Public content.** Links from news and saved files must lead to Square Enix's sites. All text is shown as plain text. Pages and pictures have size limits that also hold after decompression.
- **Workflows.** Actions are pinned, permissions are minimal and no input reaches a script unquoted. `actionlint` is clean. `zizmor` has two uncertain notes about environment files, three before, but both steps only store where a tool of the build computer is. It also suggests a newer way to write local actions.
- **Programs.** Both are position independent with full RELRO, and the packages contain the expected owners and modes.

### Open risks

- **Releases are unsigned.** `SHA256SUMS` comes from the same place as the files, so it detects a damaged download but not a compromised GitHub account.
- **Game boot patches** arrive over plain HTTP with CRC checks only. The official launcher does the same, and the code is XIVLauncher's.
- **14 unmaintained crates** remain, all of them required by GPUI 0.2.2. None has a known vulnerability. They are `async-std`, `instant`, `paste`, `pin-utils`, `proc-macro-error2`, `rustls-pemfile`, `rustybuzz`, `ttf-parser`, `zbus_names`, `zvariant` and `zvariant_derive`. Two of them are there in two and three versions.
- **Three advisories about unsound code** concern `git2`, which only the new interface tests use. No release contains it.
- **GPUI limits.** A pasted password stays in GPUI's Wayland clipboard cache until the clipboard changes, and password fields look like normal text to input methods.

## Size

Release builds on Debian 12 with Rust 1.100.0 and Qt 6.4.2. The packages contain the time of the commit, so their sizes change by a few kilobytes from commit to commit.

| File | Before | Now | Change |
| --- | --- | --- | --- |
| `ffxiv-native-launcher` | 46,380,664 | 28,565,456 | −38% |
| `aethergate-qml` | 16,613,312 | 12,259,496 | −26% |
| AppImage | 55,589,368 | 41,355,768 | −26% |
| DEB | 21,654,704 | 12,824,240 | −41% |
| RPM | 22,578,016 | 13,499,000 | −40% |
| AppImage, unpacked | 152,362,608 | 102,361,584 | −33% |
| DEB, installed | 62,996,181 | 40,827,157 | −35% |
| RPM, installed | 61,812,709 | 40,826,645 | −34% |

The size of the new Windows program is unknown. In 1.0.0 it has 27,529,216 bytes.

What made the difference:

- **Whole-program optimization and no symbol tables** (`a796fe3`): the programs shrink from 63.0 to 40.8 MB. This makes a release build slower. On four cores, the commands of the Windows job took 268 instead of 152 seconds and up to 4.1 instead of 2.0 GiB of memory. I ran them on Linux and for Linux.
- **Stronger compression** in all three formats (`09e407b`). It costs nothing at startup: the AppImage prints its version after 11.2 instead of 13.9 ms.
- **ICU data** (`09e407b`): Qt uses this library only to sort names in its own file dialog, so the AppImage keeps the sorting rules of all languages and drops the other 28 MB. Sorting 2,040 names in 181 languages with 8 sets of options gives the same order as before.
- **The Windows icon** (`c55c950`) shrinks from 373 to 121 KB, because its largest picture is now stored as PNG. All seven pictures are the same in every pixel.

Artwork files are untouched. `assets/realm.png` and `assets/realm.svg` are used nowhere, but they are in no program either, so I left them.

Nothing unused is left: something requires each of the 62 libraries and 12 QML plugins in the AppImage, and the code uses every crate it names.

Rejected: packed relocations (RELR), which would need a newer glibc, and folding identical functions, which saves 1%.

## Performance

Measured with the packaged programs on a computer with a Radeon graphics card, in an isolated session with an existing configuration and a window of 1243×1340.

### Startup, offline

Two series in which old and new programs took turns, with twelve later starts each. The time to the first frame is accurate to about 10 ms, so it has not changed.

| | First frame | CPU time | Memory (RSS) |
| --- | --- | --- | --- |
| Standard interface, before | 59–70 ms | 180–210 ms | 118–119 MiB |
| Standard interface, now | 59–71 ms | 150–170 ms | 104–106 MiB |
| Qt interface, before | 184–185 ms | 260–270 ms | 222–223 MiB |
| Qt interface, now | 173–190 ms | 250–270 ms | 210–212 MiB |

The first start after an update takes longer in the Qt interface, because Qt compiles the pages and keeps the result: about 0.6 seconds, as before.

### Memory in use

RSS in two series, with a saved character that has 48 pictures.

| | After a tour of all pages | After ten more visits to Character | After 50 visits |
| --- | --- | --- | --- |
| Standard interface, before | 139 MiB | 186 MiB | 219–224 MiB |
| Standard interface, now | 122 MiB | 146 MiB | 154–166 MiB |
| Qt interface, before | 256–257 MiB | 312–327 MiB | 372–378 MiB |
| Qt interface, now | 237–243 MiB | 252–256 MiB | 258–259 MiB |

- In the standard interface, replaced pictures stayed in graphics memory (`910ce3e`). It grew from 142 to 398 MiB over 50 visits and now moves between 142 and 206 MiB. 120 visits showed no further growth.
- The Qt interface kept up to three copies of each picture and now keeps one (`c36d95c`). It also left scattered memory pools behind, which are now limited to two (`315335f`).

### Network

One start with the network on, counted by a proxy, the same in both interfaces. How many connections the first start opens depends on timing: ten starts needed 19 or 20, one of an earlier build 14.

| | Before | Now, first start | Now, later starts |
| --- | --- | --- | --- |
| Connections | 23 | 19 to 20 | 7 |
| Received | 2.9 MB | 2.3 MB | 0.3 MB |
| Extra processes | 22 | 0 | 0 |

Event pictures appear after about 0.8 instead of 1.1 seconds from the second start on. While the player is in the game, the launcher no longer asks for the World status every three minutes (`07c6602`).

### In the background

- When idle, the standard interface uses 10–20 ms of CPU time in 5 seconds and the Qt interface none, both as before. Neither draws anything then. The rest is GPUI's own loop, which wakes up for every frame of the screen.
- With artwork rotation on and the window minimized, both interfaces now stop completely under KWin: 0 ms in 25 seconds, where the old standard interface used 70 ms and 35 MiB more. A compositor that keeps asking hidden windows to draw keeps the rotation going in the standard interface.
- With rotation on, the standard interface decodes each wallpaper again instead of keeping all three. This saves about 48 MiB and costs about 0.1 seconds of CPU time per change.

## Reliability

### Launcher updates

- A slow download no longer fails after 15 minutes. Only 30 seconds without any data end an attempt (`c4a6195`).
- After an interruption, the download continues where it stopped. With the real 1.0.0 release, a cut connection and a stall both resumed at the right byte, and the result matched GitHub's digest.
- **Cancel download** is new in both interfaces (`2517474`). Unfinished downloads of a closed launcher are removed at the next start.
- The replacement also works on NTFS and network drives, which can't exchange two files in one step.

### Playing and signing in

- **Cancel** now stops a game update (`fe337b1`, `c349493`). Before, cancelling 12 test patches still installed all 12. A patch that is already being installed finishes first, and partial downloads continue later.
- A companion that had installed a patch never exited and kept about 100 MB of memory. It exits now, and Aethergate ends an older one five seconds after its last message.
- After a full disk, aria2 left an empty control file and refused every later update. The companion now removes such a file (`f107cbd`).
- "Game status unknown" no longer replaces a session that has just ended (`ea2b44b`).
- A busy system no longer makes the Steam handoff fail (`b92fa6c`).

### Settings and setup

- A save that succeeded is no longer reported as failed on filesystems that can't sync a folder (`0f01568`).
- A `config.toml` that links to another folder stays a link (`c9def7c`).
- The Steam bridge of the AppImage no longer leaves 153 MB in the temporary folder at each start, and an updated companion no longer leaves its 114 MB predecessor (`fd3021b`).

### Interfaces

- The standard interface crashed at startup if none of GPUI's own fallback fonts was installed. It now uses what is there (`6bd69d4`).
- Closing the window waits for a sign-out, a companion install and the replacement of the AppImage (`83e036d`).
- A late click on the closed setup wizard, and a layout draft without a page for Game Settings, crashed the standard interface (`83e036d`, `d164092`).
- A failed refresh emptied the events and patch notes that were already loaded (`403957f`).
- A saved character appears at once, even while another request waits up to 19 seconds for the Lodestone (`b4e547a`).
- If a worker of the Qt interface crashes, the standard interface opens. Before, Play stayed blocked (`eda2370`).
- Both interfaces now agree on pasted passwords and codes, the update dot, dates, the links and **Retry** on Home without news, and the title of **News** next to a notice.

## Shared code

Both interfaces now take these from the core instead of having their own version: date labels, cancelling, the rule for the update dot, keeping content after a failed refresh, the HTTPS client, the picture cache, and the check for chosen programs. Each keeps its own drawing code and settings.

## Build and release

- **Repeating a failed release.** **Re-run failed jobs** continues with the same commit and tag, and replaces only its own unfinished draft (`ecfd2b6`). Before, it stopped because the tag existed.
- **Reproducible packages.** Two builds of the same commit from separate checkouts, one on ten processor cores and one on four, gave the same files byte for byte: both programs, the AppImage, the DEB and the RPM (`09e407b`, `868c60c`, `d075836`). Before, every build was different. Anyone can check a release this way as long as Debian's packages have not changed. I have not compared a build from GitHub.
- **Linker.** The Qt program was linked with GNU gold, which is no longer maintained. It now uses the linker that comes with Rust, as the standard program does (`48680c9`).
- **Interface tests.** The new feature `ui-tests` draws the real standard interface without a display. CI runs these tests, and no release contains the feature.
- Versioning, asset names, the release steps and the update rules are unchanged.

## Dependencies

| Change | Reason |
| --- | --- |
| `chrono` removed | Unmaintained (RUSTSEC-2026-0543). Only date labels used it. 175 lines with tests replace it and agree with it for all 3,652,425 days between the years 0 and 9999. |
| `serde`, `serde_core`, `serde_derive` 1.0.229 replaced | Withdrawn by their author. |
| `reqwest` with `gzip` and `socks` | Compressed pages, and the SOCKS proxies that `curl` supported. |
| `blocking` used directly by the standard interface | It was already part of the program. |
| `git2` and eight more crates | Only for `ui-tests`. |
| `curl` no longer recommended by DEB and RPM, `ca-certificates` recommended instead | The built-in client needs the certificates. |

`cargo audit` checks 766 crates: 0 vulnerabilities, 0 withdrawn versions, and the 14 unmaintained and 3 unsound notices from above. `cargo deny check` passes with the new rules. With the same rules, the old lockfile fails because of `chrono` and the three withdrawn crates.

A new advisory for `zbus` 5.19.2 (RUSTSEC-2026-0752) appeared after the audit. It concerns programs that offer a D-Bus service, which Aethergate doesn't. The lockfile now has the fixed 5.19.3.

## Tests

| Check | Before | Now |
| --- | --- | --- |
| Core and standard interface, `cargo test` | 138 passed | 168 passed |
| The standard interface drawn without a display, `ui-tests` | – | 6 passed |
| Qt interface, with Qt 6.12 and with Qt 6.4.2 | 19 passed | 23 passed |
| Release scripts | 12 passed | 15 passed |
| Core alone, `--no-default-features` | 119 passed | 147 passed |
| Clippy for Linux and Windows, formatting, documentation, release check | passed | passed |
| Tests against the real Lodestone and GitHub, off by default | not run | 3 passed |
| ShellCheck, `actionlint`, desktop files | not run | passed |
| Every commit compiles together with its tests | – | 47 of 47 |

The tests of the core are part of the first line, so the table has 212 different tests now. The fixes above have regression tests wherever a test can reach them, and the new interface tests fail without their fixes.

**Unreliable tests.** One of the new tests failed once in a full run, so I repeated every test program under several times the computer's capacity. This showed mistakes in eight tests, three of them new, and none in the launcher. For example, the failing test looked for a running program before Linux listed it. They are fixed (`8a9bf7d`, `8903b5c`). The failing test's file failed in 17 of 3,193 runs before and in none of 4,260 afterwards. The Qt tests, seven copies at once, failed in 6 of 8 runs before and in none of 28 afterwards.

### Checked in a sandbox

These used the real programs, but stand-ins for everything that needs an account.

- **Update from the published 1.0.0.** Its AppImage found the new package, verified and installed it, and kept the backup, in both interfaces. The new version started with the same settings, including a comment in the file, and then updated itself the same way. GitHub's part was played by a local server.
- **Update to the published 1.0.0** with the new code and the real GitHub, with interruptions and **Cancel**.
- **Packages.** The project's own verification passes for the DEB on Debian 12 and 13 and Ubuntu 24.04 and 26.04, the RPM on Fedora 44, and the AppImage on Debian 12. On Ubuntu 22.04, whose Qt is too old, the standard interface opens instead.
- **Companion.** Built from the patches and run against local stand-ins for the login and patch servers: 8 update, 4 full disk, 4 keyring and 43 protocol cases.
- **Looks.** I photographed every page with the old and the new programs, in the two window sizes and with the settings that you use. The standard interface is the same to the pixel, except for the version number. The Qt interface differs in four places, where it now matches the standard interface: the title of **News**, the links and **Retry** on Home without news, and the name of a free company without a crest.
- **Two compositors,** KWin and one based on wlroots.

### What to test by hand

- [ ] Sign in with a real account, with a one-time password, through native Steam and through the Windows edition.
- [ ] Install a real game update, cancel it once, and play again.
- [ ] Choose **Stay signed in**, sign out, and check that the next Play asks for the account.
- [ ] Update an installed companion in the setup wizard and start the game through XLM.
- [ ] Start the Windows version, and look at its icon, the news and the pictures.
- [ ] Use the launcher behind a SOCKS proxy. The support is built in but was not tried.
- [ ] Choose files with the file choosers of your desktop.

## Not finished or not possible

- **Workflows on GitHub.** They had not run there when the audit ended. After the merge, CI and a dry run of **Publish Release** passed, including the Windows build.
- **Windows** needs a Windows computer. Here, Clippy checked the code for Windows and `llvm-rc` compiled the new icon, but the program was never linked or started.
- **GPUI's unmaintained crates** can't be replaced without a newer GPUI.

## Recommended next steps

1. **Sign releases.** Turn on GitHub's immutable releases and attestations, or sign `SHA256SUMS` with a key that the launcher knows.
2. **Build the companion in CI,** so that players get its fixes without a .NET SDK. Check the GPL's requirements for shipping it first.
3. **Update GPUI** when a release drops the unmaintained crates. `cargo` also warns that a future Rust version will reject `proc-macro-error2`.
4. **Share the artwork between both programs.** Each contains the same 4.8 MB. One copy would shorten the AppImage and the packages, but the programs would then depend on a data folder.
5. **Offer to delete old backups.** Every AppImage update leaves the previous file, about 41 MB. The launcher shows where it is and never deletes it.
6. **Show release notes as text.** Both interfaces show the raw Markdown.
7. **Ship the license texts of the Rust crates,** for example with `cargo-about`.
8. **Let Dependabot propose updates** for actions and crates.

## Draft release notes

> ### Added
>
> - **Cancel** stops a game update. It needs a companion built from this version. Update it in the setup wizard.
> - **Cancel download** stops a launcher update, and an interrupted download continues where it stopped.
> - A dot next to **Settings** shows that a new version is waiting.
>
> ### Changed
>
> - The AppImage is about 41 MB instead of 56 MB, and the DEB and RPM are about 40% smaller.
> - Aethergate uses less memory and downloads far less at each start.
> - News no longer needs `curl` on Linux.
>
> ### Fixed
>
> - Slow launcher downloads no longer fail after 15 minutes.
> - The launcher opens on systems without its usual fonts.
> - A companion exits after a game update, and updates recover after a full disk.
> - A failed refresh no longer empties events and patch notes.
> - Saving settings keeps a link to a file in another folder.
>
> ### Security
>
> - The Qt interface accepts a chosen file only from the desktop portal.
> - Signing out removes the password from every place where XIVLauncher.Core keeps it. This needs a new companion.
> - The companion no longer shows aria2's control secret to other local users.
> - Folders that the launcher creates are private to you.

## Commits

47 commits, oldest first. This report is one more.

| Commit | Subject |
| --- | --- |
| `0f01568` | fix(core): Accept a finished settings save when the folder cannot be synced |
| `ea2b44b` | fix(core): Recognize a game that ends while its status is read |
| `b92fa6c` | fix(core): Give the Steam bridge time to confirm a handoff |
| `beb6637` | fix(core): Keep passwords out of reallocated buffers |
| `c4a6195` | fix(core): Make AppImage downloads survive slow and broken connections |
| `2517474` | feat: Cancel a running launcher download in both interfaces |
| `a796fe3` | build: Optimize release builds as a whole and drop their symbols |
| `df22569` | test(core): Release a staging lock without a race |
| `f030d21` | refactor(core): Share date labels and drop the unmaintained chrono |
| `b3da0ac` | build: Replace the yanked serde 1.0.229 |
| `fe337b1` | feat(core): Cancel a game update and end companions that linger |
| `c349493` | fix(companion): Stop, exit and sign out completely |
| `5162422` | fix(qml): Accept a chosen file only from the desktop portal |
| `b4e547a` | fix(core): Show a saved character while an earlier request waits |
| `403957f` | fix: Keep loaded events and patch notes when a refresh fails |
| `9699e26` | test(core): Let a test's read survive an interrupted call |
| `6bd69d4` | fix(gpui): Open on systems without any of GPUI's own fonts |
| `910ce3e` | perf(gpui): Free unused pictures and leave GPUI's workers alone |
| `83e036d` | fix(gpui): Finish work before closing and survive late input |
| `379d8e7` | fix: Wait for a sign-out before the window closes |
| `eda2370` | fix(qml): End the program if one of its workers panics |
| `b775f05` | fix(qml): Check chosen programs, pasted text and the sign-out question |
| `c36d95c` | perf(qml): Share pictures with Qt and rebuild profiles less often |
| `07c6602` | perf: Leave the World status alone while the player is in the game |
| `361a0a2` | refactor(qml): Drop values that no page reads |
| `f107cbd` | fix(companion): Let updates recover after a full disk |
| `fd3021b` | fix(setup): Leave no old companions and unpacked AppImages behind |
| `c9def7c` | fix(core): Keep a link to settings in another folder |
| `ecfd2b6` | fix(release): Let a failed publish job be repeated |
| `09e407b` | build: Make the Linux packages smaller and reproducible |
| `48680c9` | build: Link the Qt interface with Rust's own linker |
| `21ec439` | ci: Check the dependencies for advisories each week |
| `70a54b9` | perf(core): Load public content with fewer connections and downloads |
| `a5fbf56` | docs: Describe interrupted updates, repeated releases and new functions |
| `05a1dab` | fix(qml): Show the whole title of News next to its notice |
| `d164092` | fix(gpui): Show Settings where a layout draft lacks a page |
| `315335f` | perf(qml): Leave fewer memory pools behind |
| `c55c950` | build(windows): Store the largest icon as PNG |
| `2833434` | feat(gpui): Mark Settings while an update is waiting |
| `8a9bf7d` | test: Keep tests reliable on a busy computer |
| `868c60c` | build: Give identical programs for the same source |
| `a9be07c` | fix(qml): Offer the same links on Home without news |
| `8903b5c` | test(qml): Wait until the page has stopped, not for a fixed time |
| `d075836` | build: Keep the time of the checkout out of the Qt program |
| `5a593d8` | fix(qml): Put Retry on the line of its text |
| `3b3a5d5` | fix(core): Keep the launcher's new folders private |
| `6e17461` | fix(qml): Keep Qt's folder for compiled pages private |
