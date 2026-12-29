GTA 6 Lucia Nylon Mod {VERSION}
===============================
Sheer nylon for Lucia: on the lace-top thigh-highs, and in place of the fishnet of the fishnet tights.
With a menu in the game (F1): presets, colours, shine, wet film, glitter, lace patterns, length.
By {AUTHOR}, co-author {WITH}

What you need
- One of these runners, with game build 1.0.2.1:
  - VODKA, tested with version 0.8.1.
  - Vodka Continued, confirmed in the game by a player with version 1.1.3. In the installer it is under VODKA.
  - Larp More Better (LMB), tested with version 0.9.1. The older layout, where bin\larp.exe starts the game, works too:
    confirmed by a player with 0.8.1.
  Others, like VIctory or LarpCity, are not supported yet.
- Windows 10 or 11.
- One of the two garments:
  - Fishnet: the game's own Fishnet Tights (Black). In the latest Leonida Outfitters: number 125 (110 in older versions).
  - Lace-top thigh-highs: a piece that NPCs wear. Put it on Lucia with the mod Leonida Outfitters (formerly
    Wardrobe Studio): github.com/SirReborn/leonida-outfitters. Thigh-high stockings number 113 in its latest version (97 in
    older ones). It is not in this zip.
  Only these two items change. Other tights, socks and stockings keep the game's look.
  For stockings under a skirt: put on the stockings first, then a skirt from the
  mini-skirt section.
- Story mode only.

Install
1. Extract this whole zip to any folder: right-click it, Extract All.
2. Close the game, and the launcher of LMB.
3. Double-click Install.bat and choose: 1 VODKA, 2 Larp More Better (LMB), 3 Both.
   It shows the runner it found (or you pick vodka.exe, vodka-continued.exe or larp-launcher.exe yourself), which files go where, and asks
   before it copies.
4. Start the game, put on one of the two garments, press F1.
Windows may warn you (SmartScreen, "unknown publisher"): these files are not signed, a signature costs money. Install.bat only
starts files\setup.ps1. Both are plain text: you can read them in Notepad before you run them. To go on, click More
info, then Run anyway. Only do that if you got the zip from the author.

Install by hand
Close the game. In the zip's folder "files" there are two things to copy into the mods folder (make it if there is none):
- VODKA: the mods folder beside vodka.exe (Vodka Continued: beside vodka-continued.exe)
- LMB: the mods folder beside larp-launcher.exe, usually %LOCALAPPDATA%\larp-more-better\mods
1. files\LuciaNylon.dll      to  mods\LuciaNylon.dll
2. files\lace (the folder)   to  mods\LuciaNylon\lace
If mods has a harisnya.dll, take that one out: only one of the two can work.

Settings
Each runner has its own: mods\LuciaNylon\LuciaNylon.ini, with the presets. What you change in VODKA does not change LMB. To take
them along, copy that file from one to the other while the game is closed.

Update
Close the game and the launcher, run the new Install.bat. Your settings, presets and own lace patterns stay.

Remove
Close the game and double-click Uninstall.bat. It has the same three choices and asks whether to keep your settings and presets.
By hand: delete mods\LuciaNylon.dll and the folder mods\LuciaNylon.

The menu
F1 opens and closes it, Esc closes it. Mouse, or Tab, the arrows and Enter. A change shows at once and is lost when the game
ends, unless you save it: "Save changes", or "Save as new preset". F11 goes to the next preset without the menu.
A preset saved for the thigh-highs also keeps the lace pattern and color, the lace height, the length and the top edge. One
without them (the shipped ones, and those from before 1.3.2) leaves them as they are.
The slider "Wet film" is an oily, wet shine that goes beyond Shine 100%; 0% is without it. The preset "Wet look" is black,
completely smooth, without any pattern. It is the last of the ten shipped ones.
For a surface without any pattern with another preset, set Front coverage and Side coverage to 100%. This also hides the leg tattoo.
All settings are also in mods\LuciaNylon\LuciaNylon.ini, with a line about each.

Hotkeys
F1, Advanced, Hotkeys, Change: click a key, press the new one, alone or with Ctrl, Shift or Alt. Saved at once, no restart.
Esc cancels, Reset brings F1 and F11 back. Keyboard only.
Forgot the key? The first line of mods\LuciaNylon\LuciaNylon.log names both. To go back, write these two lines under [general]
in mods\LuciaNylon\LuciaNylon.ini, or take them out:
menu_key = F1
next_preset_key = F11

Dots in the fabric at a low resolution
F1, Advanced, Smoothing. Auto works below about 1800 lines and does nothing at 4K, Off is as before 1.5.0, Strong is the
smoothest, made for 1080p. At 1080p and below Auto is as strong as Strong.
At 1080p and below it hides tattoos under the fabric, at 1440p they look fainter. If you do not want that, choose Off.
If the legs get darker or lighter with it, change skin_tone in the ini.

Known limits
- Length and Lace height change these thigh-highs on everybody who wears them, NPCs too.
- DLSS or DLAA is advised: the cloth is a fine pattern that needs smoothing over time.
- No menu with XeSS frame generation. The nylon works, and so does the ini.
- The preset Original is the game's own look, without nylon. Choose another preset for that.
- With RivaTuner or ScriptHookVI, clothes loaded in the first seconds may keep the old look: put them on again or restart the game.
- A controller still moves the game while the menu is open.
- Within about 3 cm of the hollow of the knee the band can fold when the leg bends. The five length buttons keep clear of it.
- The top edge skin fix may show the lace through a finger on it from about 10 mm on. Take the least that hides the skin.
- Other mods that replace the same textures can clash with this one.
- On VODKA the mod sets LARP_GPU_DETILE=0 for the running game: it then unpacks textures on the processor and not on the graphics card,
  which is where the mod can change them. Nothing is saved: without the mod it is as before.
- On LMB three of its texture packs (ttdb_peds_0_3, 1_3 and 2_3) are not used while the mod is there; the game's own archives are
  read instead. The packs stay as they are.
- On LMB there is no nylon while LARP_SHADER_PACK_ONLY=1 is set. Its launcher (0.9.1) sets 0, also with pre-baked shaders.

Trouble
F1, Advanced, Copy report puts a summary on the clipboard, without folders and without your user name: paste it into a bug report.
mods\LuciaNylon\LuciaNylon.log says what happened in the last run (LuciaNylon.old.log: the run before). With a bug report send
that file, LuciaNylon.ini, the version of VODKA or LMB, your graphics card, and what you wore and saw. If the installer failed, also Install.log
beside Install.bat. They are plain text: look through them first, a folder's name may tell more than you want.

Licence
Copyright (C) 2026 majkremes.
GPL-3.0-or-later (LICENSE.txt): it has code of VODKA in it. Others' work: THIRD-PARTY.txt.
The source is in this zip: LuciaNylonMod-{VERSION}-source.zip. You do not need it to play.
It is also at https://github.com/majkremes/gta6-lucia-nylon-mod

An unofficial fan mod, not affiliated with Rockstar Games or Take-Two. No game files are included.
