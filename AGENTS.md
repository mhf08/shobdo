# Shobdo (শব্দ): guide for coding agents

A Windows keyboard (TSF text service, Rust) that types Bangla the Avro way. Design and reasons: `docs/design.md`.

## Commands (PowerShell)

| Command | Does |
|---|---|
| `./dev.ps1 test` | All tests, about a minute at first. No installation needed |
| `./dev.ps1 check` | Tests, release build, and size, memory, speed and no-network limits |
| `./dev.ps1 release` | What GitHub runs for a release: build, then the limits that do not depend on speed |
| `./dev.ps1 build` | `target/release/shobdo-setup.exe` and the files in it |
| `./dev.ps1 notices` | Refresh `THIRD-PARTY-NOTICES.txt` after changing dependencies |
| `./dev.ps1 enable` | Only puts the installed keyboard in the user's Win+Space list. No admin rights. **Only when the owner of the PC asks** |
| `./dev.ps1 install` / `uninstall` | Changes the user's PC and needs admin rights. **Only when the owner of the PC asks** |
| `./mac.sh test` / `build` / `try` | Shobdo for Mac, on a Mac. `try` installs it and types with it: only on GitHub's Macs (`mac.yml`) |

## Map

| Path | Holds | Windows code? |
|---|---|---|
| `crates/engine` | Letters to Bangla words. `avro.rs` = exact spelling; riti = other suggestions; `english.txt` = English words in Bangla spelling, and abbreviations; `own.rs` = the user's own words | No |
| `crates/session` | When a word starts, changes and ends; the list | No |
| `crates/keyboard` | TSF, key codes, list window, registration | Yes |
| `assets/` | The logo and icon, both drawn by `assets/logo.py`. | |
| `crates/settings` | The user's choices and own words (registry), colours, and the Shobdo window (`shobdo-settings.exe`): `window.rs` = pages and controls, `draw.rs`, `guide.rs`, `system.rs` | Yes |
| `crates/setup` | `shobdo-setup.exe`: `lib.rs` = files, shortcut and the Installed-apps entry; `main.rs` = questions and administrator rights | Yes |
| `crates/mac` | Shobdo for Mac. `keys.rs`, `typing.rs`, `choices.rs`, `place.rs` and `my_words.rs` need no Mac. `controller.rs` is the bridge to macOS, `list.rs` the list, `window/` the Shobdo window (a program of its own inside the app), `package/` the installer | Mac code |

Put logic in the lowest crate that can hold it: those tests need no Windows. Most tests read "these keys in, this text out".

The user guide is `crates/settings/src/guide.rs`, a page of the Shobdo window on Windows and on the Mac (`MAC` chooses the keys it names). A test types its examples into the engine. Update it when behaviour changes. No scrolling: a test checks that every page fits.

## Rules that must not be broken

1. **Words never mix.** Whatever ends a composition must also end the `Session`. Never send Backspace to an app.
2. **Exact spelling equals Avro.** `avro_golden.tsv` comes from Avro's own code. Never edit it to make a test pass.
3. **A panic never reaches the app.** Every COM entry point goes through `guard`.
4. **No `RefCell` borrow across a TSF call.** TSF calls back into us at once.
5. **No logging of keys or text. No network code. No telemetry.** The one exception is a suggestion the user picked (`settings::picks`): never from password boxes or private windows, and the user can switch it off.
6. **No GPL code or data.** Record new data in `docs/data-sources.md`.
7. Bangla ড় ঢ় য় are single code points (U+09DC, U+09DD, U+09DF).

## Not obvious

- Picks are a file, not in the registry: Windows gives Store apps (Notepad) a private copy of the registry and of any folder they make in AppData, but lets them write to a folder that exists. So only ordinary apps make the folder.
- Bangla or English is one value for all apps (`GUID_ENGLISH`, a global TSF compartment). It lasts until sign-out. Tests use a name of their own, and all tests of it are one test, because a program has only one.
- Ctrl+Space switches, Ctrl+Shift+Space turns a selection into Bangla. Not F12: Avro takes it, and browsers open their developer tools. `cargo run -p bangla_tsf --example switching` presses both for real, from an ordinary terminal, with the keyboard installed.
- For the boxes of older programs (no text services) Windows shows a keyboard an empty document, marked `TF_SS_TRANSITORY`. The selection is only in the box itself: `old_box.rs`. Chrome sets the same mark on full documents, so the window class counts, too.
- Tests choose US keys for their own program. Otherwise Windows loads the installed Shobdo into them, and it answers in place of the one tested.
- The older RichEdit (`RICHEDIT50W`) cannot undo any word typed over a selection. The newer one can.
- riti prints and saves nothing here on purpose: it would panic on a damaged file.
- `keys_sent_directly` exists because Windows accepts a key sink only from an installed keyboard.
- `finish()` may run one message later than asked. `press_locked` covers the gap.
- Without Visual C++, `.tools` has two small stand-ins (source in `tools/gnu-shims`). With GNU `ld` programs crash at start, so LLVM's linker is used.
- Build the DLL only with `./dev.ps1 build`. Plain `cargo build` skips whole-program optimisation (the crate is also a test library), which leaves unused networking code in the file.
- Notepad's text box cannot draw an underlined or growing Bangla word. `is_like_notepads_box` works around both, and `tests/drawing.rs` compares pictures.
- The list follows Windows light, dark and high contrast, read once per word. Red is only for one small dot: very little, like salt.
- The keyboard reads the choices and the user's own words at the start of each word. Tests use `settings::test_key()`, never the user's own key.
- `crates/settings/build.rs` writes the icon and manifest as a .res file itself. GNU `ld` cannot read it; LLVM's and Microsoft's linkers can.
- Windows sends focus notices only to the program in front, so tests hand them to the keyboard directly. A test that waits for a real one fails now and then.
- Run `install`, `enable` and `uninstall` from an ordinary terminal. Inside a packaged app Windows keeps registry changes for the user in a private copy: the keyboard is then missing from Win+Space, and a check from the same app does not show it.
- The Shobdo window draws its own buttons (`button_proc`): Windows' drawing fades and shows two texts at once. Pictures of every page: set `LOOK_PICTURE` to a folder and run `cargo test -p settings`.
- Popups switched the user to English until 0.4 gave the keyboard a layout with the Bangla language. Windows may use the old one until a restart. `cargo run -p bangla_tsf --example popups` shows it and `layouts` prints what Windows knows, both from an ordinary terminal, with the keyboard installed.
- The list window has no drop shadow: the shadow alone took 1.5 ms per key.
- In a real text box a key takes 7 to 13 ms. About 5 ms of that is the box redrawing the word.
- A pushed tag `v1.2.3` makes GitHub build the installer and a draft release (`release.yml`). Publish only what GitHub built: it has Control Flow Guard, which the toolchain in `.tools` cannot add.
- The installed `shobdo-setup.exe` is the installer without its files: it can only remove. `dev.ps1 build` makes it first and puts it in the real one.
- An app that is too busy to be asked may still be a password box. `press_locked` asks again before the first letter. RichEdit never passes the password label on, so "no answer" must stay "not a password".
- `README.md` links straight to the installer of one version, twice. Change both links with every release.
- The public address is only in `Cargo.toml` (`repository`). The feedback link and the installer read it from there.
- `dev.ps1 build` hides the names of local folders in the finished files, and a test checks it.
- Mac code can be checked here: `cargo check -p mac --target aarch64-apple-darwin --target-dir target/mac-aarch64`. Only linking needs a Mac.
- macOS makes one controller for each text box. They share one `Typing`, and a word belongs to the box it was started in.
- The Mac version has no signature from Apple, on purpose (it costs money every year). macOS runs it all the same, but only a person can switch it on, in System Settings.
- macOS gives a keyboard only key events made by the system, and only from the active app. `examples/box.rs` shows two ways that work. If letters stay English, build with `TELL=1 ./mac.sh build`: Shobdo then notes its steps, never the keys, in `/tmp/shobdo-tell.txt`. Never publish such a build.
- "Add it" in the Mac window makes System Settings ask "Allow Shobdo to enable Shobdo?". Only a person can press Allow, so `try.sh` writes the choice into the settings of the test Mac instead.
- The Mac pictures (`examples/look.rs`) appear in the notes of the run on GitHub, in pieces: `package/sheet.py`. The full ones are in the run's files, which need a sign-in.
- A pushed tag `mac-test-2` makes GitHub publish a Mac test version **at once**, not as a draft (`mac-release.yml`, text in `crates/mac/package/notes.md`). **Only when the owner asks.**
