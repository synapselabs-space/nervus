<p align="center">
  <img src="brand/nervus-banner.png" alt="Nervus" width="680">
</p>

<p align="center">
  <b>Is it your Wi-Fi, your router or your provider? Nervus knows.</b><br>
  A small, quiet connection monitor for Windows. Everything it measures stays on your PC.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-11-0A7F7B" alt="Windows 11">
  <img src="https://img.shields.io/badge/Rust-native-0A7F7B" alt="Written in Rust">
  <img src="https://img.shields.io/badge/size-2%20MB-0A7F7B" alt="2 MB">
  <img src="https://img.shields.io/badge/account-none-0A7F7B" alt="No account">
</p>

<p align="center"><b><a href="https://github.com/synapselabs-space/nervus/releases/latest/download/Nervus-Setup.exe">Download for Windows</a></b></p>

<p align="center">English · <a href="README.de.md">Deutsch</a></p>

![The overview with live ping, packet loss and outages](docs/overview.png)

## Install

Download [Nervus-Setup.exe](https://github.com/synapselabs-space/nervus/releases/latest/download/Nervus-Setup.exe) and open it. That is all: no administrator, no questions. Nervus keeps itself up to date and can be removed in the Windows settings like any other app.

It needs Windows 11 (Windows 10 should work but is untested). Nervus is not signed with a paid certificate yet, so Windows may show "Windows protected your PC". Choose **More info**, then **Run anyway**.

## What it does

Nervus tests your connection every two seconds and remembers what happened, so you can look up the evening when your game lagged.

- **Finds the culprit.** It tests your router and two internet servers separately, so it can tell trouble at home from trouble at your provider.
- **Report for your provider.** One click turns outages, packet loss and response times into a PDF for the support team. [See a sample](docs/sample-report.pdf).
- **Speed test.** Download, upload and how much your ping suffers on a full line, compared with what your contract promises.
- **Slow hours.** Shows at which time of day your line gets worse.
- **Game sessions.** Ping, spikes and the likely cause for every session.
- **Warnings** when ping, packet loss, Wi-Fi signal or cable speed cross your limits.
- **PC usage**, if you want it: app times, key counts, mouse clicks and distance.
- **Discord status**, if you want it: you choose what others see.

| | |
|---|---|
| ![Live latency graph](docs/network.png) | ![Speed test](docs/speed-test.png) |
| ![Provider report and game sessions](docs/reports.png) | ![Discord status settings](docs/discord.png) |

The screenshots show example data.

## Light on your PC

Nervus runs all day, so it has to be small: a single 2 MB file without a browser inside. Next to the clock it uses about 15 MB of memory, with the window open about 45 MB. Only the part of the window that moves is drawn again.

## Privacy

- **No account, no telemetry.** Measurements are stored only on your PC, in `%LOCALAPPDATA%\studio.synapselabs.nervus`.
- **Keys are only counted.** Nervus stores how often each key was pressed, never the order or the text. Mouse positions and Wi-Fi names are never stored.
- **Recording is off until you turn it on.** That applies to games, app times, keys and mouse as well as the Discord status.
- **What goes online:** pings to your router, Cloudflare (`1.1.1.1`) and Google (`8.8.8.8`). If they stay unanswered, Nervus tries a plain connection instead. The speed test uses Cloudflare and only runs when you start it. Twice a day Nervus looks for a new version on GitHub, which you can switch off. These servers see your IP address, like any website does.
- **The Discord status** never contains your IP address, provider or device names.

## Build it yourself

You need [Rust](https://rustup.rs) and the [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with "Desktop development with C++". Then run this in the project folder:

```powershell
powershell -ExecutionPolicy Bypass -File .\Build.ps1
```

This tests, builds and installs Nervus. With `-BuildOnly` nothing is installed.

## Contributing

Found a bug or have an idea? Open an issue. Code is welcome as a pull request, we review each one before it gets in. [CONTRIBUTING.md](CONTRIBUTING.md) shows how, [AGENTS.md](AGENTS.md) explains the structure and the rules.

## Licence

Nervus is free software under the [GPL-3.0](LICENSE): use it, change it, share it. If you pass on a changed version, its code has to be open too. The licence does not allow you to use the names and logos of Nervus and Synapse Labs as your own brand.

## Credits

Made by [Synapse Labs](https://synapselabs.studio). The font is [Manrope](https://github.com/sharanda/manrope), under the [SIL Open Font License](app/nervus/assets/Manrope-OFL.txt).

Nervus is not affiliated with Cloudflare, Google, Discord or Microsoft.
