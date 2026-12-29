# GTA 6 Lucia Nylon Mod

Sheer nylon for Lucia: on the lace-top thigh-highs, and in place of the fishnet
of the fishnet tights. A DLL for the `mods` folder of VODKA, Vodka Continued or Larp More
Better (LMB), with a menu in the game.

<!-- Pictures. Put the files into docs\ and take the comment marks of the line away.
![The menu in the game](docs/menu.png)
![Thigh-highs with the Floral lace](docs/floral.png)
![The lace patterns](docs/patterns.png)
![The whole look](docs/full.png)
-->

- Nylon that is sheer where the leg faces you and darker toward the edges
- Live menu (**F1**, or a key of your choice), ten presets, and presets of your own
- Colours for the leg and the lace, shine, an oily wet film, glitter, reinforced toe
- Smooth nylon at 1080p instead of dots, and nothing changed at 4K
- Any length from 6 cm longer thigh-highs down to an ankle sock, with a lace band of 1.5 to 12.3 cm
- Ten lace patterns with relief, and patterns of your own
- A top edge that lies close to the thigh: natural, straight or scalloped
- Fixes for skin that shows through at the ankle, on the leg and at the top edge

Story mode only. An unofficial fan mod, not affiliated with Rockstar Games or
Take-Two. No game files are included, here or in the zip.

## What you need

- One of these runners, tested with game build 1.0.2.1 on one PC with Windows 10:
  - **VODKA**, tested with version 0.8.1 (commit da4549a, built from its source).
  - **Vodka Continued**, confirmed in the game by a player with version 1.1.3. In the installer it is under VODKA.
  - **Larp More Better (LMB)**, tested with version 0.9.1, with frame generation off and on. The older layout, where
    `bin\larp.exe` starts the game, works too: confirmed by a player with 0.8.1.

  Others, like VIctory or LarpCity, are not supported yet.
- One of the two garments:
  - **Fishnet**: the game's own *Fishnet Tights (Black)*. In the latest Leonida Outfitters: *Fishnet Tights* number
    **125** (110 in older versions).
  - **Lace-top thigh-highs**: a piece that NPCs wear. Put it on Lucia with
    [Leonida Outfitters](https://github.com/SirReborn/leonida-outfitters)
    (formerly Wardrobe Studio): thigh-high stockings number **113** in its latest version (97 in older ones). It is a mod
    of its own and not bundled.

  Only these two items change. Other tights, socks and stockings keep the game's look.

  **Stockings under a skirt:** put on the stockings first, then a skirt from the mini-skirt section.

## Install

1. Download `LuciaNylonMod-1.6.0.zip` and extract all of it.
2. Close the game and LMB's launcher, then double-click `Install.bat` and choose:
   **1** VODKA (Vodka Continued too), **2** Larp More Better (LMB) or **3** Both. It shows the runner it found, or lets you
   pick `vodka.exe`, `vodka-continued.exe` or `larp-launcher.exe` yourself, shows which files go where, and asks before
   it copies. No administrator rights, no internet.
3. Start the game, put on one of the garments, press **F1**.

The files are not signed, so Windows may warn you (SmartScreen: *More info*, *Run
anyway*). `Install.bat` only starts `files\setup.ps1`; both are text that you can
read first.

**By hand:** the `mods` folder is

- VODKA: beside `vodka.exe`, Vodka Continued: beside `vodka-continued.exe`
- LMB: beside `larp-launcher.exe`, usually `%LOCALAPPDATA%\larp-more-better\mods`

Make it if there is none. Copy `files\LuciaNylon.dll` into it, and the folder `files\lace` to
`mods\LuciaNylon\lace`.

**Two runners, two sets of settings:** each has its own `mods\LuciaNylon\LuciaNylon.ini`, with its own presets,
and its own `lace` folder. To take them along, copy the ini from one to the other while the game is closed.

**Update:** close the game and the launcher, run the new `Install.bat`. Settings, presets and your own patterns stay.

**Remove:** `Uninstall.bat`, which asks the same three choices and whether to keep your settings; or delete
`mods\LuciaNylon.dll` and `mods\LuciaNylon`.

## Menu

F1 opens and closes it, Esc closes it. Mouse (click, drag, wheel), or Tab, the
arrows and Enter; Shift makes steps fine. A change shows at once and is lost with the run unless you
save it. **F11** goes to the next preset without the menu.

*Save changes* and *Save as new preset* on the *Thigh-highs* tab also keep the lace's pattern and colour, *Leg matches
lace color*, *Length*, *Lace height* and *Top edge* in the preset. Choosing it, in the menu or with F11, brings them
back. A preset without them, such as the ten shipped ones and those saved before 1.3.2, leaves them as they are; to
add them to one of your own, choose it, set the lace and press *Save changes*. They work with *Original* too, but that
one cannot hold them. The skin fixes and *Top edge fit* are the same for all presets.
*Thigh*, *Over-knee*, *Knee-high*, *Calf* and *Ankle* set both at once; the two sliders fine-tune.
**Black & red** is a black leg made for a red lace: choose the red yourself, for
example `#e01111` under *Lace band pattern and color*, *Custom*.
**Wet look** is solid black under a film of oil. Its slider *Wet film* is on both tabs, for every preset: 0 is the
fabric as it was. It lies on the leg; of the laces only Plain satin takes it.

**A surface without any pattern:** set *Front coverage* and *Side coverage* to 100%, with any preset. Below that the fabric
is see-through, and its fine pattern can show. At 100% it also hides the leg tattoo. *Wet look* is set so already.

### Hotkeys

**F1, Advanced, Hotkeys, Change**: click the menu's key or the next preset's, then press the new one, alone or with
Ctrl, Shift or Alt. It is saved at once and works without a restart. Esc leaves the key as it was, *Reset* brings F1 and
F11 back.

- F1 to F24, letters, digits, Pause, Insert, Delete, Home, End, Page Up and Page Down. Not Esc, Enter, the Windows keys or
  a mouse button, and the two cannot be the same.
- The menu warns of keys known to be in use, and takes them all the same: F3 (Leonida Voices), F4 (VISE), F9 and F10
  (VODKA; LMB has F10 too), and a letter or digit
  alone, which the game uses.
- Keyboard only: there is no key for a controller.

**Forgot the key?** The first line of `mods\LuciaNylon\LuciaNylon.log` names both, and so does a `keys:` line after a
change. To go back, open `mods\LuciaNylon\LuciaNylon.ini` and write in `[general]`:

```
menu_key = F1
next_preset_key = F11
```

or take those lines out: a missing or wrong key means the default. It works in the running game too.

## Smoothing

The fabric is see-through because pixels of it are left out, and DLSS or TAA blends them over a few frames. At a low
resolution the dots can stay visible. *Advanced*, **Smoothing** helps with that:

- **Auto** goes by the size of the picture on the screen and follows it while you play. From about 1800 lines on, so at
  4K, it does nothing. Below that the holes take turns in a more even pattern, and part of them is filled with fabric that
  has skin colour mixed in: 40% at 1440p, all of it at 1080p and below, there the same as *Strong*. Colour and
  brightness stay about as they are.
- **Off** is the fabric as it was before 1.5.0.
- **Strong** fills all of it at any resolution. It is made for 1080p: at 4K it hides the tattoo and changes the color.

**Smoothing hides tattoos under the fabric at 1080p and below**, because the filled part covers the skin's own detail; at
1440p they look fainter. If you do not want that, choose **Off**: the tattoo shows as before, and so do the dots.

While smoothing does something, *Dither steps* does not count. The skin colour is
worked out from pictures of Lucia; if the legs get darker or lighter with Smoothing, change `skin_tone`. With *Leg matches lace color* and the
game's own lace colour only the pattern changes, nothing is filled. *Status* and *Copy report* say what it does now.

## Settings

`mods\LuciaNylon\LuciaNylon.ini` is written at the first start. A saved change
applies in the running game within a second.

| Section | Setting | Values | Default | |
|---|---|---|---|---|
| `[general]` | `menu_key` | F1 to F24, a letter, a digit, `PAUSE`, `INSERT`, `DELETE`, `HOME`, `END`, `PAGEUP`, `PAGEDOWN`, alone or like `Ctrl+Shift+F9` (`Ctrl`, `Shift`, `Alt`); `none` | `F1` | opens the menu |
| | `next_preset_key` | the same, but another key | `F11` | the next preset. Its older name `profile_key` is still read |
| | `profiles` | names, by comma | all ten | the presets and their order; `original` is the game's own look |
| | `wet_look_preset` | `true`, `false` | `true` | *Wet look* is in the list also if the ini is of before 1.6.0 and has no section for it |
| | `dither_steps` | 1, 2, 4 to 64 | `8` | how many patterns of the cloth take turns; does not count while `smoothing` does something |
| | `smoothing` | `auto`, `off`, `strong` | `auto` | against dots at low resolutions, see above |
| | `skin_tone` | `#rrggbb` | `#a8765c` | the skin colour that smoothing mixes in, each part up to `d1` |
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
| | `wet_film` | 0 to 1 | 0 | a film of oil over it: beyond `sheen` 1 sharper and brighter light, and no relief of the cloth |
| | `glitter` | 0 to 1 | | strength of the sparkles |
| | `glitter_density` | 0 to 1000 | | cells of 1000 with a sparkle |
| | `glitter_twinkle` | 0 to 1 | | how much they come and go |
| | `leg_follows_lace`, `lace`, `lace_color`, `lace_edge`, `length_cm`, `lace_height_cm` | as in `[combfix]` | none | thigh-highs only. While the preset is chosen they count, not those of `[combfix]`; one that is not there, has a bad value or names a missing pattern leaves that setting as it is |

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
- The preset *Original* is the game's own look: no nylon. Choose another preset for that; the menu says so too.
- If the mod comes too late to see the game's swap chain made, and frame generation is loaded, there is no menu in that
  run. The log says so.
- If another mod takes a place from this one, the log has a
  `CONFLICT` line, and *Advanced*, Status names the mod.
- With RivaTuner or ScriptHookVI, clothes loaded in the first seconds may keep the old look: put them on again or
  restart the game.
- A controller still moves the game while the menu is open.
- Within about 3 cm of the hollow of the knee the band can fold when the leg bends. The five buttons keep clear of it.
- The top edge fix draws the lace nearer to the camera. From about 10 mm on it begins to show at the edges
  of a finger that lies on it, from about 15 mm on through the whole finger or the other thigh. The slider ends at 10.
- Far away the game draws the garment with few corners: there the edge cannot follow the thigh as closely.
- Other mods that replace the same textures can clash with this one.
- F11 is also the key with which VODKA dismisses its performance alerts. *Hotkeys* gives the next preset another.
- On VODKA the mod sets `LARP_GPU_DETILE=0` for the running game. VODKA normally unpacks the
  game's textures on the graphics card; so it does that on the processor, where
  the mod can change them on their way. It may cost some processor time while the game loads
  (not measured). Nothing is saved: without the mod it is as before.
- On LMB three of its texture packs (`ttdb_peds_0_3`, `1_3` and `2_3`) are not used while the mod is there, as
  the stockings' textures are in them; the game's own archives are read instead. The packs stay as they are.
- On LMB there is no nylon while `LARP_SHADER_PACK_ONLY=1` is set: LMB then takes only programs it has ready. Its
  launcher (0.9.1) sets 0, also with pre-baked shaders. 1 comes from an override of your own, or from starting `larp.exe`
  or `Launch-Larp.cmd` directly in an installation that was converted with its shaders. The log says so.

## Trouble

**F1, Advanced, Copy report** puts a summary on the clipboard, without folders and without your user name: paste it
into a bug report.

`mods\LuciaNylon\LuciaNylon.log` says what happened (`LuciaNylon.old.log`: the run
before). With a bug report send it, `LuciaNylon.ini`, the version of VODKA or LMB, your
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
The names are in `Cargo.toml` alone. The player's zip has the source zip in it.

### Tests

`cargo test` needs no game data. `-- --ignored` runs those that need a desktop and a graphics
card. Tests against the game's own textures and programs are left out, as they need
files that may not be here. `examples/host.rs` tries the built DLL in a small window, `examples/wrapper.rs` stands
for other mods there, `examples/overlay.rs` for an overlay that takes over the submissions as RivaTuner does.
`installer/test.ps1` tries `Install.bat` and `Uninstall.bat` of the built zip in made-up folders.

### How it works

- The title's import of `D3D12XboxCreateDevice` is taken over (on LMB at once, as the game is there before the mods), then the methods that
  create pipelines. The pixel and mesh programs of peds' cut-out cloth get code
  of ours, which acts only where a texture carries our marks.
- Copies of textures are detoured. The game's levels are known by hash alone
  (`src/textures/known_levels.rs`) and replaced on their way to the card.
- The thigh-highs' vertices are changed in the same way, in the rest pose, so that the game's own
  skinning, shadows and motion vectors follow. No program of the game is changed for that. A vertex
  slides up on the garment's own surface and takes over the bones' weights of its new place; above
  the band a few fitted numbers say how the thigh goes on.
- To write to a texture that is on the card already, the mod waits until it saw the list that filled it submitted, and
  writes on that same queue. If an overlay keeps those calls from the detour for good, the queues' own table of methods leads
  to the mod instead: set once, and only when that was measured.
- Input is hooked only while the menu is open (`GetForegroundWindow`, `SetCursor`, the window's messages), and never
  a controller's.
- The menu is drawn into the picture before it is presented.
- What does not match is logged and left as the game has it.

| | |
|---|---|
| `src/nylon` | the look, its textures, the lace, the code for the programs |
| `src/textures.rs`, `src/live.rs`, `src/programs.rs` | which level is which; changes in the running game; the patched programs |
| `src/fit.rs`, `src/mesh.rs` | length and band height; the mesh on the card |
| `src/hooks` | everything that reaches into the game |
| `src/runner.rs`, `src/lmb.rs` | which runner it is; what is different under LMB |
| `src/about.rs`, `src/log.rs` | what the log and the report say |
| `src/smoothing.rs` | when the holes are smoothed, and how much |
| `src/control.rs`, `src/settings.rs`, `src/ini.rs`, `src/hotkey.rs`, `src/laces.rs` | what is worn now, the settings, the keys, the patterns |
| `src/menu`, `src/screen.rs` | the menu |
| `crates/larp-shader` | parts of VODKA's crate |
| `font`, `lace`, `installer` | the menu's font, the patterns, the installer |

Source: <https://github.com/majkremes/gta6-lucia-nylon-mod>

Made by majkremes, with Claude (AI, Anthropic) as co-author. *texmod* in comments is the author's earlier, unpublished patch of the runner, from which the
look was taken over.

## Licence

Copyright (C) 2026 majkremes.
GPL-3.0-or-later ([LICENSE](LICENSE)), as it has code of VODKA (skuza-oss/vodka) in it. What
was taken and changed, and everybody else's work: [THIRD-PARTY.md](THIRD-PARTY.md).
