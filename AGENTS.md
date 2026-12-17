# Nervus: structure and rules

For everyone who works on the code, people and AI assistants alike (`CLAUDE.md` only points here). Keep this file current: a new page, rule or measured value also means a new line here.

## What it is

Nervus is a Windows app by Synapse Labs. It tests the internet connection every two seconds and shows ping, packet loss, outages, game sessions, speed tests and, if wanted, PC usage.

Since version 2.0 everything is native Rust: no browser, no Python, no graphics driver, one `nervus.exe` of about 2 MB. The Python version (up to 1.3.1, last commit `a903aad`) is only part of the history. Do not bring any of it back.

## Working with the maintainers

- The maintainers are not programmers. Answer in their language (usually German), short and without jargon. Make technical decisions yourself and give the reason in one sentence.
- Commit and push only when a maintainer asks for it.
- **Publishing a release, changing the visibility of the repository or the licence is never your decision.**
- Say honestly what was not tested.

## What must never happen

1. **Measurements leave the PC.** No account, no telemetry, no crash reports over the network. The only connections are: tests of the router, `1.1.1.1` and `8.8.8.8` (pings, or a connection to port 443 if they are filtered), the speed test to `speed.cloudflare.com` after a click, the search for updates on GitHub (after the start and every 12 hours, can be switched off), and Discord through its app on the same PC while the switch is on.
2. **Keys:** only how often each key was pressed is counted. Never store order, single times or text, not even briefly for a test.
3. **Mouse:** never store positions, only clicks and distance.
4. **Wi-Fi names** are never read.
5. **Discord** never gets IP address, provider, network or device names.
6. **Whatever records something about the user is off at first** (games, apps, keys, mouse, Discord), and so is starting with Windows.
7. **Private keys** of the former Pro version (`Lizenz-PRIVAT`, `private-key*`) never enter the repository. Keep their lines in `.gitignore`.

When something about stored or sent data changes, change the privacy section of both READMEs too.

## Folders

| Path | Content |
|---|---|
| `app/core` | The logic: what counts as an outage, a spike, a game session. Pure calculation without network, disk or clock, so all of it can be tested. |
| `app/nervus` | The program: measuring, storing, window, tray icon. |
| `brand` | Logos and the loop video of the waves. `brand/discord` holds the four pictures of the Discord application, their names must stay `nervus`, `good`, `warn`, `paused`. |
| `docs` | Screenshots and sample report for the READMEs, with example data. |
| `Build.ps1` | Tests, builds and installs on this PC. |
| `Release.ps1` | Builds and signs a release into `dist`, with `-Draft` also as a draft on GitHub. |

### `app/core/src`

| File | Task |
|---|---|
| `lib.rs` | `Monitor`: takes every round of tests and reports events (spike, warning, outage, back to normal), limits, sums per day |
| `journal.rs` | Values per hour and the list of outages for the report |
| `games.rs` | Recognises games, evaluates sessions and their likely cause (home network or internet route) |
| `activity.rs` | Sums of keys, clicks, distance and app times |

### `app/nervus/src`

| File | Task |
|---|---|
| `main.rs` | Start, window, tray icon, messages from Windows, carries out the wishes of the interface (`grant`) |
| `state.rs` | What is known right now (`Nervus`), the measuring thread, `Options`, and `Snapshot`: the only thing the interface gets to see |
| `store.rs` | The SQLite file with all tables |
| `net.rs` | One round of tests: pings, adapter, Wi-Fi signal |
| `speed.rs` | Speed test (WinHTTP, 8 connections, 7 seconds each for download and upload) |
| `install.rs` | Installs, exchanges and removes Nervus, entry in the list of apps, shortcuts |
| `update.rs` | Looks for a new version, checks signature and file |
| `report.rs` | The PDF for the provider, written without a library |
| `discord.rs` | Discord status through the local pipe of the Discord app |
| `system.rs` | Program in the foreground, key names, start with Windows, counting input |
| `texts.rs` | Shared texts and formats, English and German |
| `gfx.rs`, `waves.rs`, `motion.rs`, `splash.rs` | Drawing, waves, smooth movement, opening animation |
| `view/mod.rs` | Layout of the window, side bar, clicks, scrolling, numbers of the elements |
| `view/parts.rs` | Shared controls: switch, button, slider, number box, choices, stat cards |
| `view/<page>.rs` | One page each: `overview`, `network`, `speed`, `history`, `reports`, `ranking` (apps and keyboard), `mouse`, `settings`, `discord`, `setup` (first start) |

## How data flows

1. A thread in `state.rs` measures every two seconds (`net.rs`) and hands the result to `core`.
2. `core` decides what happened. `state.rs` counts and saves every 30 seconds.
3. The window gets a `Snapshot` and draws it. It never changes anything itself but sends a `Wish` (for example `Wish::Options` or `Wish::Speed`) that `main.rs` carries out.
4. The usual tests rest during a speed test, otherwise there would be false warnings.

Data is stored in `%LOCALAPPDATA%\studio.synapselabs.nervus\nervus.db`, errors go to `errors.txt` beside it, reports to `Documents\Nervus`. Measurements are deleted after about 400 days (`KEEP_DAYS`), so a new table also needs a line where `store.rs` deletes. New fields in `Options` need a default, so old settings stay readable. Data of the Python version is not taken over.

## Setup and updates

- **There is no separate installer.** `Nervus-Setup.exe` is the same program: if its name contains "setup", it copies itself to `%LOCALAPPDATA%\Programs\Nervus`, makes the shortcuts and starts Nervus. `nervus.exe --uninstall` removes it (`--quiet` without questions, measurements stay).
- A release has two files: `Nervus-Setup.exe` and `nervus-update.txt` (version, SHA-256, signature, one per line). Installed copies read the second one from the newest published release. Drafts and private repositories are invisible to them.
- **Only updates signed with our key are installed** (ECDSA P-256, public part in `update.rs`). Never weaken or skip that check, and never put the private key into the repository or on GitHub. Without the key nobody can update installed copies any more, so it needs a backup.
- The new program lies beside the running one until Nervus restarts: by itself while the window is closed and nobody plays, or with the button at the bottom of the window. Only the installed copy updates itself.
- `NERVUS_UPDATES=<address>` uses another server for tests. Together with another `LOCALAPPDATA` and `NERVUS_HOME` the whole way can be tried beside the real Nervus. Shortcuts, the list of apps and the start with Windows are shared, so save them before.
- The C runtime is built in (`app/.cargo/config.toml`), otherwise Nervus would not start on a fresh Windows.

Publishing a new version: raise the version, adapt `docs/release-notes.md`, commit and push, run `Release.ps1 -Draft`, install the file from the draft once, and only then a maintainer publishes it.

## Being light is a feature

- **No browser, no Tauri, no Electron.** A trial with Tauri needed 400 MB of memory.
- **Direct2D runs in software on purpose** and draws into a picture in memory (`gfx.rs`). A graphics driver alone needs more memory than all of Nervus.
- **Only what moves is drawn again.** Drawing the whole window 60 times a second costs about 45 % of a processor core. The overview therefore only draws the waves and the ping (`draw_waves`), the network page only the graph (`plot` and `Gfx::limit`), other pages nothing at rest. Anything new that moves permanently needs the same treatment. The test `a_partial_picture_equals_a_whole_one` proves that both look the same.
- Reference values (December 2026, percent of one core): overview 11 %, network 23 %, quiet pages, covered window and tray below 1 %. Memory: about 45 MB with the window open, about 15 MB in the tray. Measure again after larger changes, with nothing else running.
- A closed window is freed completely, only the tray icon stays.
- New libraries only if Windows itself cannot do it.

## Rules for the interface

- **Only the element under the mouse lights up.** Each one has its own number (constants in `view/mod.rs`), a test finds duplicates. Moving values of a page get a free range above `PAGE_VALUES`, the comment there lists the ones in use.
- **Everything that moves goes through `motion.rs`** (soft start, soft stop, no overshoot). If animations are switched off in Windows, values jump to their target.
- **Every visible text in English and German** with `t.pick("English", "Deutsch")`. Simple words, real umlauts, no dashes as punctuation.
- **The smallest window is 480 x 620.** Every page has to look good at widths of 480, 800, 1172 and 1700.
- Colours only from `gfx.rs`, controls only from `view/parts.rs`.
- **"Cable to the router" is not the speed of the internet line.** Windows only knows the speed up to the router. Never label it as if it were the internet speed, that is what the speed test is for.

## Build and test

Needed once: [Rust](https://rustup.rs) and the Visual Studio Build Tools with "Desktop development with C++".

```powershell
powershell -ExecutionPolicy Bypass -File .\Build.ps1
```

It installs with the setup of Nervus itself. `-BuildOnly` installs nothing, `-Tray` starts Nervus without a window afterwards. Single steps, inside `app`:

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets
cargo build --release
```

- `NERVUS_PICTURES=<folder>` saves pictures of every page in every size and both sample reports during the tests. **Look at them after every change of the interface**, green tests are not enough. The screenshots in `docs` come from there (1172 wide).
- `NERVUS_HOME=<folder>` starts Nervus with its own data beside the real one.
- `cargo test -p nervus -- --ignored --nocapture real_line` runs a real speed test.
- `nervus.exe --tray` starts without a window, `nervus.exe --quit` ends the running one after everything is saved.

Something is done when the tests pass, the pictures look right and it was tried in the real app.

## Git

- Commit messages in English.
- The repository is public since 17.12.2026. Whatever is pushed can be read by everybody at once and stays in the history.
- `main` is protected: pull requests need the approval of a maintainer, and the history cannot be overwritten. Only the maintainers push directly.
- Contributions from outside arrive as pull requests (`CONTRIBUTING.md`). Only a maintainer accepts them, never an AI on its own. The code is under GPL-3.0, so new libraries need a compatible licence.
- The version is raised in `app/nervus/Cargo.toml`, `app/core/Cargo.toml` and `app/nervus/assets/nervus.rc` (four entries) together. The app reads it from `Cargo.toml`.

## Open points

- Windows 10 was never tried. The icon font falls back to the older one there.
- The program is not signed, so Windows warns on other PCs at the first start.

Left out on purpose: Pro version and licence keys (everything is free), the old classic design, and a donate button until there is a link for it.
