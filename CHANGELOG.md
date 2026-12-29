# Changes

## 1.6.0

- NEW: *Wet film* slider (F1, both tabs): an oily, wet shine that goes beyond Shine 100%. 0% is the old look
- NEW: *Wet look* preset: black, completely smooth, no pattern
- Your own presets look the same as before
- UPDATING: close the game and the launcher, run the new `Install.bat`. Settings and presets stay

## 1.5.0

- NEW: Smoothing (F1 > *Advanced*): Auto / Off / Strong. Smooth nylon at 1080p instead of dots
- NEW: Vodka Continued is supported, and the installer finds it
- Auto is off at 4K, so nothing changes there. At 1440p it is light
- At 1080p Auto hides the leg tattoo. Choose Off to see it
- UPDATING: close the game and the launcher, run the new `Install.bat`. Settings and presets stay

## 1.4.2

- **Hotkeys**: the key for the menu and the one for the next preset can be changed, *Advanced*, *Hotkeys*. Alone or with
  Ctrl, Shift or Alt, saved at once. F1 and F11 stay the defaults. In the ini: `menu_key`, `next_preset_key`
  (`profile_key` is still read).
- RivaTuner (RTSS) and ScriptHookVI: presets, length and lace show at once again. They showed late or not at all while
  another mod or overlay held the submissions to the card. The fix goes by what is measured, not by names. Confirmed in
  the game with both.
- With the menu closed no input hook of this mod is in place any more; those the open menu needs come and go with it.
  A controller was never hooked.
- Kerosene: the D-pad, A and X no longer reach the game while its menu is open. This mod left the memory page with the game's
  import writable, so Kerosene did not find the game's controller functions. Every page written to now gets its
  protection back, and the log and *Copy report* say so. Confirmed in the game.
- **Copy report** also lists what is loaded for input, what this mod has in place, and the keys.
- The log's first line names the keys. The README has the item numbers of the latest Leonida Outfitters.
- Now confirmed in the game: the fixes of 1.4.1 for Larp More Better's older layout (0.8.1) and for VISE. The one for
  MFGUnlocker was confirmed later.

## 1.4.1

The first two fixes were made from players' reports and the source of Larp More Better, and tried with small stand-ins.
Since confirmed in the game: the older layout, VISE and MFGUnlocker.

- Larp More Better's older layout (`bin\larp.exe`): a fix for the missing nylon. The game is mapped before the mods
  there, and 1.4.0 waited for something that was over.
- A fix for the menu that did not come up with MFGUnlocker, and with VISE in that older layout.

Also new:

- The menu and the Status say it when the preset is *Original*, the game's own look without nylon.
- The log says more: layout, graphics card, frame generation, mods, which textures were not changed and why, and a
  `CONFLICT` line when another mod keeps calls from this one.
- **Copy report** on the *Advanced* page.

## 1.4.0

- Works with Larp More Better (LMB): nylon, lace and the F1 menu
- The installer now asks: VODKA, Larp More Better or both
- Clearer log and status messages

## 1.3.2

- Presets now also save the lace pattern, lace color, lace height, length and top edge.

## 1.3.1

- No more skin through the leg when the lace is narrow and the stocking long: the cloth is stretched from below the
  knee on, and goes out wherever it lay in the leg. Only a stocking whose lace starts higher than the game's changes.
- **Leg skin fix** on the *Advanced* page (`leg_fix_mm`): the leg between ankle and lace is drawn nearer to the camera.
- *Length* and *Lace height* show their minus sign.
- A new installation starts with Dense lace and a top edge fit of 1 mm. An update keeps your settings.

## 1.3.0

- **From thigh-high to ankle sock**: *Thigh*, *Over-knee*, *Knee-high*, *Calf* and *Ankle* in the menu. *Length* and
  *Lace height* reach that far now, and the pattern keeps its proportions.
- **Top edge skin fix** works. In 1.2.0 it did nothing with many of the game's programs, Lucia's among them, and never
  with the preset Original in its own lace colour.
- **Top edge fit** on the *Advanced* page draws the edge in to the thigh. It replaces 1.2.0's close top edge
  (`snug_top`), which lay too far back; an old `snug_top` line does nothing.
- A new Plain satin: a finely ribbed elastic band, half matte, with a straight edge of its own.

## 1.2.0

- The top of the lace lies close to the thigh all round, and moves with the skin there: no more skin through the
  edge from behind, no more gap in front. `snug_top = false` gives the shape of 1.1.1.
- **Top edge skin fix** on the *Advanced* page, for what a pose may still push through.
- **Top edge**: Natural, Straight or, new, Scalloped, in place of the switch. Your old choice is kept.
- Five new lace patterns with scalloped edges of their own: Rose, Baroque, Leopard, Gothic, Butterfly.
- Patterns of your own can bring their own edge too (see the README).

## 1.1.1

- **Length** and **Lace height** follow the leg: no bare patches above the knee any more, and the band's
  upper edge no longer stands off the thigh. The cloth also bends with the right part of the leg when
  she walks, crouches or sits.
- *Advanced* no longer warns of textures when nothing is wrong.
- The installer also finds a VODKA inside VI Vehicle Workshop.

## 1.1.0

- Thigh-highs: **Length** (up to 6 cm longer) and **Lace height** (up to 4 cm taller), live in the menu's
  *Fabric and fit* card. Both are off at first: then everything is as in 1.0.0.
- A fifth lace pattern: Dense lace.

## 1.0.0

First release.

- Sheer nylon on the lace-top thigh-highs and in place of the fishnet tights.
- A menu in the game (F1), nine presets, presets of your own.
- Colours for the leg and the lace, shine, glitter, reinforced toe.
- Four lace patterns with relief, patterns of your own, a straight top edge.
- Ankle skin fix.
- An installer and an uninstaller.
