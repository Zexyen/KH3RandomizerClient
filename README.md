# KH3 Randomizer Client
An offline seed generator and installer for the Kingdom Hearts 3 Randomizer, for Windows and Linux. It makes the same kind of seeds as the website, puts them in the game for you, and doesn't need anything else installed.

![The seed and pools page](docs/pools.png)

# How to Play
**The mod makes the game treat your existing saves as corrupted.** The client backs up the saves it can find before the first install. If it can't find them, back them up yourself first.

1. Download the client from the [releases page](https://github.com/Zexyen/KH3RandomizerClient/releases) and unpack it. Run `kh3-randomizer.exe` on Windows or `kh3-randomizer` on Linux. There's also an AppImage for Linux, which only needs to be made executable. It isn't signed, so Windows may warn you the first time.
2. Choose your settings. The defaults are fine for a first run.
3. On the **Install** page, check that it found your game. If it didn't, choose the `KINGDOM HEARTS III` folder.
4. Close the game, then click **Install seed**. The first time, this also downloads the [Garden of Assemblage mod](https://github.com/Water-and-Critic/KH3-Rando-GoA/releases), which every seed needs.
5. Start the game.

The client finds games installed with Steam and the Epic Games Launcher on Windows, and with Steam (Proton), Heroic and Legendary on Linux.

![The install page](docs/install.png)

## Playing with Friends
The same seed name with the same settings gives the same seed. Export your settings on the first page and share that file along with the seed name. Everyone needs the same version of the client, as 2.0 seeds are different from 1.3.5 and website seeds.

## Updating
The client looks for a new version on GitHub when it starts, and shows it under the page list. Click **Update**, then **Restart**. It never updates without asking, as seeds can be different between versions. If you're offline, it skips the check.

Version 2.0.0 can't update itself, so download the next version by hand.

## Installing by Hand
Click **Save seed to a folder** on the Install page. Copy the `.pak` file to `KINGDOM HEARTS III/Content/Paks/~mods` in your game folder, together with the pak from the [Garden of Assemblage mod](https://github.com/Water-and-Critic/KH3-Rando-GoA/releases). Don't rename the seed, otherwise the mod asks for your starting choices in the game again. If there's no `~mods` folder, create it. Only keep one seed in there.

## Changing Items and Spoiler Logs
The **Items and spoilers** page shows where everything is, and lets you swap items, enemies, bosses and party members. Every seed is saved with a `SpoilerLog` file, which you can load on the same page. Logs from 1.3.5 and the website work too.

![The items and spoilers page](docs/items.png)

## Removing the Randomizer
Click **Remove the randomizer** on the Install page. Other mods and your saves stay. To get your old saves back, copy them from the `save-backups` folder to where they came from. Each backup has an `original location.txt` with the path. The backups are in `%APPDATA%\KH3Randomizer` on Windows and `~/.local/share/KH3Randomizer` on Linux.

# How to Build
You need [Rust](https://rustup.rs) 1.95 or newer.

```
cargo build --release
```

The result is one file, `target/release/kh3-randomizer` (`.exe` on Windows). The game files it changes are built into it.

To build the Windows version on Linux, install MinGW-w64 and run:

```
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

Run the tests with `cargo test --release`. `tests/golden.rs` checks that the client can still make the exact files 1.3.5 made, which it needs for reading old spoiler logs. If you change how items are randomized, keep that path the same by checking for `legacy`.

| File | What it does |
| --- | --- |
| `src/randomizer.rs` | Decides what goes where |
| `src/hints.rs` | Writes the Secret Report hints |
| `src/tables.rs` | Reads and changes the game's data tables |
| `src/seed.rs` | Turns the result into game files, and handles spoiler logs |
| `src/pak.rs` | Packs the files into a `.pak` |
| `src/install.rs` | Finds the game, backs up saves and installs |
| `src/update.rs` | Finds and installs new versions of the client |
| `src/main.rs` | The window |
| `assets/` | Game files and names |

## Making a Release
The updater needs a few things from each GitHub release, otherwise clients won't see it:

- The version in `Cargo.toml` and the tag are the same, for example `2.1.0`, and higher than the last one.
- It's marked as the latest release, and isn't a draft or pre-release.
- For the AppImage, it has a file ending in `_linux.AppImage`.
- It has a `.zip` ending in `_windows.zip` with `kh3-randomizer.exe` in it, and a `.tar.gz` ending in `_linux.tar.gz` with `kh3-randomizer` in it.

To make the AppImage, put the Linux build in a folder with the files from `packaging/` and run [appimagetool](https://github.com/AppImage/appimagetool):

```
mkdir -p AppDir/usr/bin
cp target/release/kh3-randomizer AppDir/usr/bin/
cp packaging/kh3-randomizer.desktop LICENSE AppDir/
cp assets/icon.png AppDir/kh3-randomizer.png
ln -s usr/bin/kh3-randomizer AppDir/AppRun
ARCH=x86_64 appimagetool AppDir KH3RandomizerClient_2.1.0_linux.AppImage
```

# How to Contribute
**If you would like to make changes to this project, you can fork from the default branch to get started. Once you have completed working on a bug fix or feature, please submit a Pull Request back into main with your changes.**

# Credits

## Main Developers
[CriticPerfect](https://twitter.com/critic_perfect) and [WaterKH](https://twitter.com/water_kh) are the main developers for this project. CriticPerfect mainly focused and headed up the UE4 portion that allowed the game to talk with the custom actors and files generated from the website, as well as created the Station of Awakening and Garden of Assemblage levels. WaterKH created the seed generator website/client, made several different actors to communicate with the website's generated seed and reverse engineered the files needed for the seed generator to randomize everything currently supported in the KH3 Randomizer.

## Artists
There were so many talented people that contributed so much to this project artistically and they put so much hard work and effort into each of their projects. Please commission them if you are looking for work to be done, this project is a testament to the quality they can produce:

- Kimpchuu: They created the initial website's design and also created the Proof of Fantasy
- Mr. Matthews: They created the icons falling in the main menu & the logo for the KH3 Randomizer 
- NotSoMewwo: They created the 3D Render and Animation of the treasure chest for the Reveal Trailer
- Tatsoomaki: They conceptualized the Randomizer Keyblade (Pandora's Power) and created the Reveal Trailer
- dallin1016: They 3D modeled the Randomizer Keyblade (Pandora's Power) and created it in-game

## Distinguished Beta Testers & Supporters
I (waterkh) wanted to recognize these testers as they went above and beyond, testing and running back saves to diagnose, or help make it easier to diagnose, what the problem was. Theses people also showed little anger or annoyance with the development team as they were aware that bugs were likely and they always were mostly positive throughout the entire development cycle:

- PreferredWhale6: None of this would exist without her constant support. She kept me going during the most difficult time when creating this free mod for every type of KH fan to enjoy.
- Bio-Roxas: Bio was also a huge reason this reached the finish line, propping me up, promoting me early on in the development cycle and just the constant behind the scenes support when I needed to chat through problems or bugs.
- SuperSpikeGhettiBros: Mike and Jason, by far, were the best beta testers I've ever worked with. They always had positive attitudes working on and off stream helping me identify issues and find bugs. They both brought exceptional speedrunning and challenge run experience with them when testing the KH3 Randomizer, as well as just chill casual runs.
- Tatsoomaki: A veteran of running competive KH2FM randomizers, Tatsoo exceeded expectations as a beta tester, bringing with him knowledge of different strats that are utilized throughout KH3 speedruns.
- ShibuyaGato: Another veteran of running competive KH2FM randomizers, Shibuya also brought strats specifically around running randomizers, allowing her to give us valuable feedback we could improve the KH3 Rando experience with.
- RegularPat: Pat's most notable contribution was to test old patches when new ones released. On a more serious note, Pat's experience is what I expect most people's to be: a new way to experience KH3. And he helped move our development towards a variety of different opinions and views, not just for competitions or speedrunners.
- damo279: A different experience-based, analytical approach, Damo was able to identify bugs that not many people would think to try or do, leading to the discovery of a major bug. He also gave us, much like Pat, a different experience when approaching the KH3 Randomizer.
- Violin: Violin was the one that approached us to create a Discord to house the community for the KH3 Randomizer. With this server, there was feedback that helped handle several bugs.

## Discord Bug Testers & Contributors:
There were several people that helped by submitting bugs, participating in community polls and other things. We can't name them all here, but you can find them in the Discord server under #bug-reports and #development-discussion. I did want to list a couple of people that did stand out though.

- Rudabegga: They pointed us towards hosting with DigitalOcean, which has made the online seed generator the most stable it's ever been.
- Clara The Classy: They did an amazing job cross-referencing treasure chest data to verify that chests were being properly shown on the website with the correct text.
- SwiftShadow: They helped by contributing code to the hint system, allowing easier to follow hints, modular amount of hints per report and added a new category to map to.
- SonicShadowSilver2: They helped by contributing meaningful descriptions to the overall hints used by the hint service.

You can also join the [Kingdom Hearts 3 Randomizer Community Discord](https://discord.gg/qf42CZfVBr) to help, find people to play the KH3 Rando with or discuss this project in general.
