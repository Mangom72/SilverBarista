<p align="center"><img src="../assets/icon.png" alt="" width="96" height="96"></p>
<h1 align="center">SilverBarista</h1>

<p align="center">
  <strong>Plays the Silver Palace coffee workshop minigame for you. Press F8.</strong><br>
  A coffee macro for Windows
</p>

<p align="center"><a href="../README.md">한국어</a></p>

<p align="center">
  <img src="images/window-en.png" alt="SilverBarista window with score, goal, tickets and game window settings" width="430">
</p>

SilverBarista reads the order cards on screen, picks the beans, cup and toppings, plays the timing bar, and ends the round and claims the reward once your goal is met. It only looks at the screen and uses the mouse and keyboard. It does not touch game files or memory.

> [!WARNING]
> Macros may break the game's terms of service and can get your account penalized. Use at your own risk. There is no detection avoidance.

## Requirements

- Windows 10 or 11 (x64). No runtime needed.
- **Silver Palace set to Korean.** The macro recognizes Korean text on screen. Only the app itself is available in English.
- A **16:9** game screen

Built and tested in fullscreen at 2560x1440. It also works with other windows that show the game. The locally installed game has not been tested.

## Install

1. [Download SilverBarista.exe](https://github.com/Mangom72/SilverBarista/releases/latest/download/SilverBarista.exe) and run it. It is a single file of about 9 MB and there is no installer.
2. To find it in Windows Search, press **Add** under **Advanced → Start menu and Windows Search**.

The program is not signed, so Windows SmartScreen may warn you the first time. Compare the file with the SHA-256 on the [release page](https://github.com/Mangom72/SilverBarista/releases/latest) before running it.

The app follows your Windows language. To change it, use **Advanced → 언어 / Language**.

## Quick start

1. Set the game's **UI language to Korean**. The macro does not work in other languages.
2. Pick the game under **Game window**. On first run the app looks for Silver Palace. If you play in another window, pick that one from the list.
3. Set **Tickets to use**. Don't enter more than you have.
4. Start a coffee round in the game and press **F8**. Press it again to stop.

Every 500 points earns one box, up to 50 per round, and claiming a box costs 2 tickets. When the goal is met the macro ends the round, claims and stops. If a round ends early, or the goal needs more than one round, it claims and retries.

To spend everything you have left, turn on **Use all tickets from the start screen** and press **F8** on the game's start screen (the one with the 제조 시작 button). The macro reads your remaining tickets, starts the round and keeps going until they are used. It does not start if it can't read the number.

Press **F8** before ending a round yourself. Otherwise the macro claims the reward and starts another round.

## Updates and privacy

The app checks GitHub for a new version when it starts and every 6 hours. It replaces the exe only if the download matches the release's SHA-256, and the new version runs after a restart. You can turn this off under **Advanced → Automatic updates**. Nothing else uses the network, and your screen, settings and logs are never sent.

## Build

You need [Rust](https://rustup.rs/) 1.95 or later and the Visual Studio C++ build tools.

```powershell
cd rust
cargo test --release
cargo build --release
```

The exe is written to `rust/target/release`. The tests never send input to the game. The `src` folder holds the older Python version (1.x).

## License

Code is under the [MIT License](../LICENSE). Images taken from the game (`assets/templates`, `tests/samples`) belong to the game's owners and are not covered by it. See [third-party notices](../THIRD_PARTY_NOTICES.md). The full license texts are also in the app under **Advanced → Licenses**.

This is a personal project, not affiliated with the developer or publisher of Silver Palace.
