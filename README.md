# GTA 6 Lucia Nylon Mod

Sheer nylon for Lucia: on the lace-top thigh-highs, and in place of the fishnet
of the fishnet tights. A DLL for the `mods` folder of the VODKA runner, with a
menu in the game.

<!-- Pictures. Put the files into docs\ and take the comment marks of the line away.
![The menu in the game](docs/menu.png)
![Thigh-highs with the Floral lace](docs/floral.png)
![The lace patterns](docs/patterns.png)
![The whole look](docs/full.png)
-->

- Nylon that is sheer where the leg faces you and darker toward the edges
- Live menu (**F1**), nine presets, and presets of your own
- Colours for the leg and the lace, shine, glitter, reinforced toe
- Any length from 6 cm longer thigh-highs down to an ankle sock, with a lace band of 1.5 to 12.3 cm
- Ten lace patterns with relief, and patterns of your own
- A top edge that lies close to the thigh: natural, straight or scalloped
- Fixes for skin that shows through at the ankle, on the leg and at the top edge

Story mode only. An unofficial fan mod, not affiliated with Rockstar Games or
Take-Two. No game files are included, here or in the zip.

## What you need

- The **VODKA** runner. Tested with version 0.8.1 (commit da4549a, built from its
  source) and game build 1.0.2.1, on one PC with Windows 10. LarpCity and
  others: not tested.
- One of the two garments:
  - **Fishnet**: the game's own *Fishnet Tights (Black)*.
  - **Lace-top thigh-highs**: a piece that NPCs wear. Put it on Lucia with
    [Leonida Outfitters](https://github.com/SirReborn/leonida-outfitters)
    (formerly Wardrobe Studio). It is a mod of its own and not bundled.

## Install

1. Download `LuciaNylonMod-1.3.1.zip` and extract all of it.
2. Close the game and double-click `Install.bat`. It finds VODKA, shows which files
   go where, and asks before it copies. No administrator rights, no internet.
3. Start the game, put on one of the garments, press **F1**.

The files are not signed, so Windows may warn you (SmartScreen: *More info*, *Run
anyway*). `Install.bat` only starts `files\setup.ps1`; both are text that you can
read first.

**By hand:** copy `files\LuciaNylon.dll` to `mods\` beside `vodka.exe`, and the
folder `files\lace` to `mods\LuciaNylon\lace`.

**Update:** run the new `Install.bat`. Settings, presets and your own patterns stay.

**Remove:** `Uninstall.bat`, or delete `mods\LuciaNylon.dll` and `mods\LuciaNylon`.

## Menu

F1 opens and closes it, Esc closes it. Mouse (click, drag, wheel), or Tab, the
arrows and Enter; Shift makes steps fine. A change shows at once and is lost with the run unless you
save it. **F11** goes to the next preset without the menu.

The lace's colour and pattern, *Length* and *Lace height* belong to the garment, not to the preset;
they work with *Original* too.
*Thigh*, *Over-knee*, *Knee-high*, *Calf* and *Ankle* set both at once; the two sliders fine-tune.
**Black & red** is a black leg made for a red lace: choose the red yourself, for
example `#e01111` under *Lace band pattern and color*, *Custom*.

## Settings

`mods\LuciaNylon\LuciaNylon.ini` is written at the first start. A saved change
applies in the running game within a second.

| Section | Setting | Values | Default | |
|---|---|---|---|---|
| `[general]` | `menu_key` | F1 to F24, a letter, a digit, `PAUSE`, `INSERT`, `DELETE`, `HOME`, `END`, `PAGEUP`, `PAGEDOWN`, `none` | `F1` | opens the menu |
| | `profile_key` | the same | `F11` | the next preset |
| | `profiles` | names, by comma | all nine | the presets and their order; `original` is the game's own look |
| | `dither_steps` | 1, 2, 4 to 64 | `8` | how many patterns of the cloth take turns |
| `[combfix]` (thigh-highs) | `profile` | a preset | `den40` | |
| | `leg_follows_lace` | `true`, `false` | `false` | the leg takes the lace's colour |
| | `lace` | `original` or a pattern's name | `Dense lace` | |
| | `lace_color` | `original` or `#rrggbb` | `original` | |
| | `lace_relief` | 0 to 3 | `1.0` | depth of a pattern |
| | `lace_edge` | `natural`, `straight`, `scalloped` | `scalloped` | the top edge: the game's own wave, a line, or small arches. `lace_straight` of older versions is still read: `true` is straight, `false` natural |
| | `lace_top` | 400 to 512 | `484` | where the line or the arches are; lower it if a dip still shows |
| | `foot_fix_mm` | 0 to 15 | `4` | ankle skin fix; the least that hides the skin is best |
| | `edge_fit_mm` | 0 to 12 | `1` | draws the top edge in to the thigh, outside and inside; what is drawn in is drawn nearer to the camera too |
| | `top_fix_mm` | 0 to 15 | `6` | for skin that comes through at the lace: the band is drawn so much nearer to the camera |
| | `leg_fix_mm` | 0 to 10 | `4` | the same for the leg between ankle and lace; it goes over into the ankle's and the band's number |
| | `length_cm` | -56 to 6 | `0` | where the top edge is on the leg: 0 as in the game, -13 over the knee, -32 knee-high, -42 calf, -54 ankle |
| | `lace_height_cm` | -6.8 to 4 | `0` | a narrower or taller band than the game's 8.3 cm |
| `[fishnet]` | `profile` | a preset | `den40` | |
| `[profile.<name>]` | `center_cov` | 0 to 1 | | thread where the leg faces you; lower is more skin |
| | `edge_cov` | 0 to 1 | | thread at the edges |
| | `edge_power` | 0.1 to 8 | | how narrow the dark edge is |
| | `toe_cov` | 0 to 1 | | toe, heel and waistband (fishnet only) |
| | `color` | `#rrggbb` | | |
| | `sheen` | 0 to 1 | | 0 matt, 1 wet |
| | `glitter` | 0 to 1 | | strength of the sparkles |
| | `glitter_density` | 0 to 1000 | | cells of 1000 with a sparkle |
| | `glitter_twinkle` | 0 to 1 | | how much they come and go |

## Your own lace

Put two files into `mods\LuciaNylon\lace`; the menu shows them within seconds.

| File | Format | |
|---|---|---|
| `<Name>.dds` | 512x512, A8_UNORM | alpha: white is thread, black is a hole |
| `<Name>.height.dds` | 512x512, R16_UNORM | relief: 0 is flat. Without this file the lace is flat |

- Only the right part counts: **x from 369 on**. The straight and the scalloped edge end it at 484.
- **An edge of its own:** if the alpha is 0 in every row of the last 8 columns or more (x 504 to 511), the pattern
  ends where you drew it, and *Top edge* neither cuts it nor adds a cord. Draw it with x 484 or a little less as its
  highest point, as in Rose. One stray pixel in those columns, and it is cut like the others.
- It repeats along y, so the top row must go on from the bottom row.
- Mipmaps are used if there are any, and made if not.
- A name with "satin" in it shines softly.
- No `#` or `;` in the name.

## Known limits

- *Length* and *Lace height* change these thigh-highs on everybody who wears them, NPCs too. Far up the
  thigh a pose may let skin through: take a little less then. Near the maximum of both, the highest
  points of the game's wavy top are held back a little at the back and inside, below the buttock.
- DLSS or DLAA is advised: the cloth is a fine pattern that needs smoothing over time.
- No menu with XeSS frame generation.
- A controller still moves the game while the menu is open.
- Within about 3 cm of the hollow of the knee the band can fold when the leg bends. The five buttons keep clear of it.
- The top edge fix draws the lace nearer to the camera. From about 10 mm on it begins to show at the edges
  of a finger that lies on it, from about 15 mm on through the whole finger or the other thigh. The slider ends at 10.
- Far away the game draws the garment with few corners: there the edge cannot follow the thigh as closely.
- Other mods that replace the same textures can clash with this one.
- F11 is also the key with which VODKA dismisses its performance alerts.
- The mod sets `LARP_GPU_DETILE=0` for the running game. VODKA normally unpacks the
  game's textures on the graphics card; so it does that on the processor, where
  the mod can change them on their way. It may cost some processor time while the game loads
  (not measured). Nothing is saved: without the mod it is as before.

## Trouble

`mods\LuciaNylon\LuciaNylon.log` says what happened (`LuciaNylon.old.log`: the run
before). With a bug report send it, `LuciaNylon.ini`, the version of VODKA, your
graphics card and driver, what Lucia wore and a picture. For the installer:
`Install.log` beside `Install.bat`. Look through them first: your user name is left out,
other folder names are not.

## Build

Windows 10 or 11, Visual Studio's C++ build tools with a Windows SDK, and
[rustup](https://rustup.rs). `rust-toolchain.toml` pins Rust, `Cargo.lock` the crates.

```
powershell -ExecutionPolicy Bypass -File build.ps1      # target\release\LuciaNylon.dll
powershell -ExecutionPolicy Bypass -File package.ps1    # builds, then dist\LuciaNylonMod-<version>.zip and -source.zip
cargo test --locked
```

The same source gives the same bytes in any folder (with the same linker). `build.ps1` keeps the
builder's paths out of the DLL: a plain `cargo build --release` does not, so run it last.
The names are in `Cargo.toml` alone.

### Tests

`cargo test` needs no game data. `-- --ignored` runs those that need a desktop and a graphics
card. Tests against the game's own textures and programs are left out, as they need
files that may not be here. `examples/host.rs` tries the built DLL in a small window.

### How it works

- The title's import of `D3D12XboxCreateDevice` is taken over, then the methods that
  create pipelines. The pixel and mesh programs of peds' cut-out cloth get code
  of ours, which acts only where a texture carries our marks.
- Copies of textures are detoured. The game's levels are known by hash alone
  (`src/textures/known_levels.rs`) and replaced on their way to the card.
- The thigh-highs' vertices are changed in the same way, in the rest pose, so that the game's own
  skinning, shadows and motion vectors follow. No program of the game is changed for that. A vertex
  slides up on the garment's own surface and takes over the bones' weights of its new place; above
  the band a few fitted numbers say how the thigh goes on.
- The menu is drawn into the picture before it is presented.
- What does not match is logged and left as the game has it.

| | |
|---|---|
| `src/nylon` | the look, its textures, the lace, the code for the programs |
| `src/textures.rs`, `src/live.rs`, `src/programs.rs` | which level is which; changes in the running game; the patched programs |
| `src/fit.rs`, `src/mesh.rs` | length and band height; the mesh on the card |
| `src/hooks` | everything that reaches into the game |
| `src/control.rs`, `src/settings.rs`, `src/ini.rs`, `src/laces.rs` | what is worn now, the settings, the patterns |
| `src/menu`, `src/screen.rs` | the menu |
| `crates/larp-shader` | parts of VODKA's crate |
| `font`, `lace`, `installer` | the menu's font, the patterns, the installer |

Made by majkremes, with Claude (AI, Anthropic) as co-author. *texmod* in comments is the author's earlier, unpublished patch of the runner, from which the
look was taken over.

## Licence

Copyright (C) 2026 majkremes.
GPL-3.0-or-later ([LICENSE](LICENSE)), as it has code of VODKA (skuza-oss/vodka) in it. What
was taken and changed, and everybody else's work: [THIRD-PARTY.md](THIRD-PARTY.md).
