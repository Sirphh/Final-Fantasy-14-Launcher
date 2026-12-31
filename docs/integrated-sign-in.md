# Integrated sign-in

Choose **Settings → Integrated sign-in** after installing the compatible XIVLauncher.Core build. **Play** keeps the Square Enix account form, one-time password prompt, update progress and launch errors in Aethergate’s launch panel. **Open external launcher** retries through the same edition’s external route after an integrated failure. You can also select **External XIVLauncher.Core** or **Official** in Settings.

**Settings → Setup wizard → Integrated sign-in** can install the compatible companion, or update an installed one, from the complete Linux publish folder built below. Choose the folder, review where the files will go, and select **Install components**. Aethergate copies the folder and checks the companion protocol before enabling it. An update removes the copy that Aethergate made before and keeps a companion that you installed by hand. In XLM it stays beside the new one as `xlcore-previous`. With native Steam and XLCore [XLM] 0.4.0 installed, the wizard can also add the Steam bridge and pre-launch hook. Select XLCore [XLM] for the matching game entry in Steam. The steps below include manual installation if you already manage those files yourself.

Use the external launcher to configure the game and Wine paths.

## Saved login

XIVLauncher.Core keeps the account in its own files and the password in your Secret Service keyring. Aethergate asks it to save, use or forget them and stores neither. The external XIVLauncher.Core window uses the same saved accounts.

| What you want | What to do |
| --- | --- |
| **Stay signed in** | Press **Play**, enter your account and turn on **Stay signed in**. Once the login succeeds, XIVLauncher.Core saves it and later launches use it. Without this option, the account is used for that launch only. |
| **Sign out or change accounts** | Choose **Sign out…** in the account menu or under **Settings → Login**. XIVLauncher.Core forgets the account it has selected, its password and its cached session. Any other account stays in its list. The next **Play** asks for an account and offers to keep it. |
| **Enter an account each time** | Choose **Settings → Login → Ask every time**. A saved login stays where it is, and the form does not offer to save another one. |

- Auto-login needs the keyring to be unlocked. The companion only uses a saved account that matches your edition, and asks for a one-time password if that account needs one.
- **Stay signed in** appears only if XIVLauncher.Core can reach a keyring.
- XIVLauncher.Core can also keep passwords in `~/.xlcore/secrets.json` when XLM starts it with that option. Signing out removes the account's password from this file too.
- **Some companions built for Aethergate 0.5.0 or earlier cannot sign out or save a login.** With one of these, **Sign out…** switches to **Ask every time** instead and says that the password is still saved. Build the companion again, update it in the setup wizard and sign out once more.

## Game updates

Aethergate shows the progress of each game update. **Cancel** stops it: a patch that is already being installed finishes first, and the next **Play** continues the downloads where they stopped. Closing Aethergate does the same.

Companions built for Aethergate 1.0.0 or earlier have no **Cancel** for updates and download every patch even if you close Aethergate. They also stay in memory after an update. Aethergate ends them once the game has closed, unless it closed first. After a full disk they can refuse every later update, until you delete the empty `.aria2` files in the patch folder, usually `~/.xlcore/patch`. Build the companion again and update it in the setup wizard to avoid all of this.

## Launch and packaging combinations

| Aethergate and route | Integrated sign-in | External route |
| --- | --- | --- |
| Native Linux x86-64, Square Enix Windows account or trial, locally built companion | Yes | Native XIVLauncher.Core, its Flatpak, or the official launcher via Wine |
| Native Steam Full Game (`39210`) or Free Trial (`312060`), XLM 0.4.0 with the Aethergate hook, bridge and compatible companion | Yes | Stock XLCore [XLM] or the official Steam path with a supported compatibility tool |
| Steam Flatpak, Snap, or a custom Steam runner | External only | Use the external route with the appropriate Steam or package setup |
| Standalone XIVLauncher.Core Flatpak or stock XIVLauncher.Core | External only | Use the existing external route |
| Official Steam or Square Enix Wine launcher | External only | Steam hands off to its selected compatibility tool. Wine starts the official launcher. |

Integrated `--offline` still lets Play contact the login and update services. `--offline` controls Lodestone requests. `--launch` keeps the display-free external handoff and its existing wait and exit behavior. For a saved Integrated sign-in selection it starts the corresponding external XIVLauncher.Core route.

## Build the Linux companion

Upstream XIVLauncher.Core initializes SDL before constructing its launcher and has no supported headless authentication interface. The two GPL-3.0 patches add a companion entry point before SDL and let the shared patcher return failures to it. The original launch path remains available in the patched executable. Aethergate and the companion are separate builds and processes. If redistributing a built companion, provide the corresponding GPL source, including the modifications and the pinned shared code. [Upstream source and build instructions](https://github.com/goatcorp/XIVLauncher.Core/tree/43529419497f9ce640669271a8b65b44501d1315) · [Upstream GPL-3.0 license](https://github.com/goatcorp/XIVLauncher.Core/blob/43529419497f9ce640669271a8b65b44501d1315/LICENSE)

Install Git, the .NET 10 SDK, `aria2`, `libsecret`, and a running Secret Service provider such as GNOME Keyring or a compatible desktop keyring. The external launcher can help set up XIVLauncher.Core’s game directory and Wine tools. Build beside Aethergate from its repository root.

```sh
aethergate_repo="$PWD"
xlcore_src="$aethergate_repo/../xlcore-aethergate"
git clone https://github.com/goatcorp/XIVLauncher.Core.git "$xlcore_src"
git -C "$xlcore_src" checkout --detach 43529419497f9ce640669271a8b65b44501d1315
git -C "$xlcore_src" submodule update --init --recursive
git -C "$xlcore_src" apply "$aethergate_repo/packaging/xlcore/0001-aethergate-companion.patch"
git -C "$xlcore_src/lib/FFXIVQuickLauncher" apply "$aethergate_repo/packaging/xlcore/0002-shared-patcher-errors.patch"
dotnet publish "$xlcore_src/src/XIVLauncher.Core/XIVLauncher.Core.csproj" \
  -c Release -r linux-x64 --self-contained -o "$xlcore_src/publish"
cargo build --locked
```

### Square Enix Windows account

Run the install commands from the same shell used to build. Copy the entire publish directory so the native libraries remain alongside the executable. Link the executable under the distinct name Aethergate searches on `PATH`.

```sh
mkdir -p "$HOME/.local/bin" "$HOME/.local/lib/aethergate-xlcore"
cp -a "$xlcore_src/publish/." "$HOME/.local/lib/aethergate-xlcore/"
ln -s "$HOME/.local/lib/aethergate-xlcore/XIVLauncher.Core" "$HOME/.local/bin/xivlauncher-core-aethergate"
```

The symlink command expects a new destination. For an existing installation, rebuild and update the companion in the same directory for protocol version 2. Ensure the desktop session includes `~/.local/bin` on `PATH`, or set `companion_command` in Aethergate’s `config.toml` to the absolute path of the compatible executable. The external launcher continues to use its own discovery rules. You can run the patched `XIVLauncher.Core` directly to open its configuration window.

### Steam account

Select **XLCore [XLM]** in the Steam compatibility settings for the entry that matches your linked service account. Install the updated hook, the Aethergate executable as the bridge, and the companion you built above. Run these commands from the repository root in the shell where you built the companion. If you use an installed Aethergate executable, link to that executable in place of the `target/debug` build. [XIVLauncher Linux installation guide](https://goatcorp.github.io/faq/steamdeck.html)

```sh
xlm_dir="$HOME/.steam/root/compatibilitytools.d/XLM"
test -x "$xlm_dir/xlm" && test -f "$xlm_dir/xlm.sh"
install -Dm644 packaging/xlm/aethergate.sh "$xlm_dir/prelaunch.d/aethergate.sh"
mkdir -p "$xlm_dir/aethergate/xlcore"
ln -sfn "$PWD/target/debug/ffxiv-native-launcher" "$xlm_dir/aethergate/steam-bridge"
cp -a "$xlcore_src/publish/." "$xlm_dir/aethergate/xlcore/"
```

Run Aethergate as the same desktop user as native Steam, with a private `XDG_RUNTIME_DIR`. The hook keeps the selected Steam entry active while Aethergate runs the companion. The bridge sends the library app ID and waits. When automatic closing is enabled, Aethergate passes a Linux process handle (pidfd) for the companion to the bridge after `game_started`. The bridge confirms receipt and waits for the companion to exit, keeping the Steam entry active after the window closes. With an older bridge or a kernel that cannot provide a pidfd, Aethergate stays open to maintain the connection. The sign-in form talks directly to the companion over its own inherited socket. Launching the game directly from Steam follows XLM’s regular startup.

Both interfaces use the same bridge, companion and hook. A working bridge is kept. If the Aethergate it leads to is later moved or removed, the wizard reports the bridge as missing, and **Install components** links it to the one you are using. Any other file at that path is left for you to review.

The bridge of an AppImage mounts it like a normal start. If that is not possible, for example without FUSE, it unpacks about 150 MB into the temporary folder. A bridge installed by Aethergate 1.0.0 or earlier always unpacks, and the files stay there until the folder is cleared. **Install components** replaces it.

## Local protocol, version 2

The frontend creates an anonymous Unix-domain socket pair and passes its peer endpoint to the selected companion on standard input. There is no listening pathname. The companion moves it to a descriptor that closes on exec, so the programs it starts get an empty standard input, and checks the kernel-reported peer PID and effective UID against its parent. Responses are newline-delimited UTF-8 JSON, with a limit of 8,192 bytes per frame including the newline.

| Sender | Message type | Fields and behavior |
| --- | --- | --- |
| Companion | `hello` | `version: 2`, `capabilities: ["login", "patch", "cancel_prompt", "sign_out"]`, and `steam_app_id` for Steam accounts. Older companions lack `sign_out` and still work for Play. |
| Aethergate | `start` | `version: 2`. Begin work after the frontend accepts the protocol version and capabilities. |
| Aethergate | `sign_out` | `version: 2`. Sent instead of `start`, and only to a companion with that capability. It forgets the saved login without contacting Steam or the login service. |
| Companion | `status` | `stage` is `preparing`, `checking`, `signing_in`, or `starting_game`. |
| Companion → Aethergate → Companion | `account` | The companion sends an `id`, and `can_save: true` if it can keep the login. The response echoes the `id` with `username`, `password`, `use_otp`, `free_trial`, and `save`. |
| Companion → Aethergate → Companion | `otp` | The companion sends an `id`. The response echoes it with a six-digit `code`. |
| Companion | `patch` | Optional `progress` from 0 through 1, `remaining_bytes`, and `bytes_per_second`. Aethergate derives ETA when both byte counts and a positive speed are available. `can_cancel: true` if the companion can stop the update. |
| Aethergate → Companion | `cancel` | Available before the connection, while the companion is waiting for a prompt response, and during an update with `can_cancel`. `cancelled` ends the session. |
| Companion | `signed_out` | The saved login is gone. This ends the session. |
| Companion | `error` | An allowlisted `code` ends the session, such as `keyring` when the password could not be removed. The UI supplies the error text without displaying raw upstream responses. |
| Companion | `game_started`, `finished` | The backend obtained a running game process, then the game session ended. A disconnect before game start is an error. |

The companion keeps account responses in memory. It writes a password to the keyring only after a successful login with `save`, and deletes one only for `sign_out`. **Ask every time** adds `--IsAutologin=false` to its command line, which overrides the saved setting for that launch. The companion avoids the upstream UID cache and launcher log sinks. Aethergate stores its route preferences only. Closing Aethergate disconnects the session. The companion checks the connection before starting the game. It keeps partial downloads, lets a patch finish that it is already installing, and leaves a running game alone. Its last message comes after all of its work, so Aethergate ends a companion that has not exited five seconds later.

## Verification

Run `cargo fmt --all --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, and `cargo test --locked --no-default-features` on Linux with local Unix sockets enabled. The fixtures cover the inherited socket, saved-login sequencing, account and OTP responses, saving a login, signing out, optional patch data, game handoff, incompatible versions, cancellation, and disconnects. The CLI checks cover the external quick-launch fallback.
