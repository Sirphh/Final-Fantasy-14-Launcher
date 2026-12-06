# Integrated sign-in

Choose **Config → Integrated sign-in** after installing the compatible XIVLauncher.Core build. **Play** keeps the Square Enix account form, one-time password prompt, update progress and launch errors in Aethergate’s Play bar. **Open external launcher** retries through the same edition’s external route after an integrated failure. You can also select **External XIVLauncher.Core** or **Official** in Config.

For auto-login, open XIVLauncher.Core once, select the account for your edition, and enable its saved password and auto-login settings. Use a Linux Secret Service keyring through XIVLauncher.Core’s normal keyring provider. The keyring must be unlocked for unattended sign-in. The companion uses only the selected matching account and prompts for its configured one-time password when needed. Entered accounts are used for that launch only. Use the external launcher to switch the saved account, update its password or configure the game and Wine paths.

## Launch and packaging combinations

| Aethergate and route | Integrated sign-in | External route |
| --- | --- | --- |
| Native Linux x86-64, Square Enix Windows account or trial, locally built companion | Yes | Native XIVLauncher.Core, its Flatpak, or the official launcher via Wine |
| Native Linux x86-64, native Steam, Steam Full Game (`39210`) or Free Trial (`312060`), XLM 0.4.0 with the Aethergate hook and local companion | Yes | Stock XLCore [XLM] or the official Steam path with a supported compatibility tool |
| Steam Flatpak or Snap, custom Steam runner, or a sandboxed Aethergate package | External only | Use the external route with the appropriate Steam or package setup |
| Standalone XIVLauncher.Core Flatpak, stock XIVLauncher.Core or stock XLM without the hook | External only | Use the existing external route |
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

The symlink command expects a new destination. For an existing installation, update the same directory. Ensure the desktop session includes `~/.local/bin` on `PATH`, or set `companion_command` in Aethergate’s `config.toml` to the absolute path of the compatible executable. The external launcher continues to use its own discovery rules. You can run the patched `XIVLauncher.Core` directly without any companion options to open its configuration window.

### Steam account

Install native XLM 0.4.0 using the XIVLauncher guide and select **XLCore [XLM]** for the FFXIV entry in the Steam client. Use the entry that matches the linked account. From Aethergate’s root, install its prelaunch hook and a separate copy of the locally built companion. These files leave XLM’s upstream installation and normal Steam Play behavior available. [XIVLauncher Linux installation guide](https://goatcorp.github.io/faq/steamdeck.html) · [XLM 0.4.0 prelaunch hooks](https://github.com/Blooym/xlm/tree/v0.4.0#pre--post-launch-scripts-advanced--experimental)

```sh
xlm_dir="$HOME/.steam/root/compatibilitytools.d/XLM"
test -x "$xlm_dir/xlm" && test -f "$xlm_dir/xlm.sh"
install -Dm644 packaging/xlm/aethergate.sh "$xlm_dir/prelaunch.d/aethergate.sh"
mkdir -p "$xlm_dir/aethergate/xlcore"
cp -a "$xlcore_src/publish/." "$xlm_dir/aethergate/xlcore/"
```

Run Aethergate as the same desktop user as Steam, with a private `XDG_RUNTIME_DIR`. Aethergate starts `steam -applaunch` for the selected library entry. XLM’s hook recognizes the launch request and uses the local build with its normal Steam compatibility environment. XLM 0.4.0 still fetches release metadata when its local launcher update is skipped. Its launcher update UI is bypassed as long as the installed companion is present. A regular Steam start uses the ordinary XLM path. Remove the Aethergate hook and payload to uninstall the integration.

## Local protocol, version 1

The frontend creates a Unix-domain socket in a per-launch directory with mode `0700`. The socket is mode `0600`, the accepted connection must have the same effective user ID, and the endpoint is removed after connection. Only the socket path crosses the process launch boundary. Responses are newline-delimited UTF-8 JSON, with a limit of 8,192 bytes per frame including the newline.

| Sender | Message type | Fields and behavior |
| --- | --- | --- |
| Companion | `hello` | `version: 1`, `capabilities: ["login", "patch", "cancel_prompt"]`, `steam_app_id` for a Steam session or `null` for a direct session |
| Aethergate | `start` | `version: 1`. Begin work only after the frontend accepts the capabilities and library entry. |
| Companion | `status` | `stage` is `preparing`, `checking`, `signing_in`, or `starting_game`. |
| Companion → Aethergate → Companion | `account` | The companion sends an `id`. The response echoes it with `username`, `password`, `use_otp`, and `free_trial`. Steam trial status comes from the library entry. |
| Companion → Aethergate → Companion | `otp` | The companion sends an `id`. The response echoes it with a six-digit `code`. |
| Companion | `patch` | Optional `progress` from 0 through 1, `remaining_bytes`, and `bytes_per_second`. Aethergate derives ETA when both byte counts and a positive speed are available. |
| Aethergate → Companion | `cancel` | Available before the connection or while the companion is waiting for a prompt response. `cancelled` ends the session. |
| Companion | `error` | An allowlisted `code` ends the session. The UI supplies the error text without displaying raw upstream responses. |
| Companion | `game_started`, `finished` | The backend obtained a running game process, then the game session ended. A disconnect before game start is an error. |

The companion keeps account responses in memory and uses the existing keyring only to read saved passwords. It avoids the upstream UID cache and launcher log sinks in companion mode. Aethergate stores its route preferences only. Closing Aethergate disconnects the session. The companion checks the connection before starting the game. An in-progress patch is allowed to finish, and a game already started continues running.

## Verification

Run `cargo fmt --all --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, and `cargo test --locked --no-default-features` on a Linux environment that allows local Unix sockets. The fixtures cover saved-login sequencing, account and OTP responses, optional patch data, game handoff, incompatible versions, cancellation, and disconnects. The CLI checks cover the external quick-launch fallback. An isolated X11 smoke test exercised the forms, patch metrics, failure recovery, external fallback, and a fixture game handoff. The built Windows-account companion opened an account prompt in Aethergate with no second window, and an isolated keyring confirmed that saved credentials selected the auto-login path. The real Steam Free Trial entry reached the compiled companion through native Steam and XLM 0.4.0. A disposable profile verified protocol negotiation, Steam initialization, the account prompt, and cancellation. The Steam Full Game path is covered by route fixtures. Live checks remain for authenticated Square Enix Windows and Steam sessions, including applying a real game patch and starting the game.
