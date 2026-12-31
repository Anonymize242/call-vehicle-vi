# Call Vehicle VI

## Your vehicles, wherever you are, in GTA VI

Open the mod menu, pick a vehicle, and it comes to you.

A free, open-source [VIper](https://gitlab.com/viper-mods-group/viper) mod for story mode, game build 1.0.2.1.

## Features

- **My Vehicles:** lists the vehicles you own. A driver brings the one you pick.
- **Distance doesn't matter:** for one that is far away, one just like it is put near you, with the paint and parts yours
  had when you were last close to it.
- **Save This Vehicle:** sitting in something you like? Keep it on My Vehicles, with its paint, parts and engine power. Up to
  40 of them.
- **All Vehicles:** every vehicle in the game, by make. The one you pick is put near you, empty.
- **Boats & Jet Skis:** put on the water near you.
- **Call My Boat:** brings the boat you were in last, so you're never left swimming.
- **Send Driver Back:** calls off a driver.
- Every vehicle that is on its way or put near you is marked on the map.

Everything is in the mod menu.

## Install on LMB

This is the setup the mod was tested on.

1. Download `Call-Vehicle-VI-v0.1.9.zip` from this page's **Releases** and extract it.
2. Close the game.
3. Copy `viper_call_vehicle.dll` into `%LOCALAPPDATA%\VIper\mods`. Create the folder if it isn't there.
4. Copy `LMB\lmb_throw_loader.dll` into the `mods` folder of your LMB folder, the one with `larp.exe`. It is
   the same file in all my mods. **Replace it if you have one from before 31 December 2026**: older ones don't start
   this mod.
5. Optional: copy `LMB\viper.toml` next to `larp.exe` for the R3 + D-pad down menu. Without it, the menu is View +
   D-pad down. If you already have that file, copy the lines over instead.
6. Start the game.

To uninstall, close the game and delete `viper_call_vehicle.dll`. Delete `lmb_throw_loader.dll` too if you don't use any of my
other mods.

**Other runtimes** (Darner, VIctory, LARP and so on) are untested. Install VIper, copy the mod into
`%LOCALAPPDATA%\VIper\mods`, and leave `lmb_throw_loader.dll` out.

**Nothing happens?** Look for `lmb_throw_loader.log` and `viper-call-vehicle.log` in LMB's `mods` folder. If they aren't there, check
steps 3 and 4. When you report a problem, attach both.

Windows' Smart App Control can block mods like this one, because the files aren't signed. If it does, the mod doesn't
start. Windows then shows a notification, or you can look in Windows Security under App & browser control.

## Known limits

- This is an early version. Putting one just like your own near you when yours is far away is brand new and has had little
  testing.
- That one is a stand-in. Your own stays where you parked it, with what is in its trunk.
- Saved vehicles are kept by the mod, not by the game: they aren't in your garage. Picking one makes a new one just like it, or
  brings the same one while it is still around.
- Vehicles from All Vehicles aren't yours: the game may remove them like any other.
- An impounded vehicle may be missing from the list.

## More of my mods

- [Headhunter VI](https://github.com/Anonymize242/headhunter-vi): Hitman's melee throw: snap to the head and throw
- [Drop Pin Saves QoL](https://github.com/Anonymize242/drop-pin-saves): save anywhere and load right where you were
- [Outfit Swap VI](https://github.com/Anonymize242/outfit-swap-vi): take the clothes of someone who is down, and change on the fly
- [Phone Dialer VI](https://github.com/Anonymize242/phone-dialer-vi): a dial pad on the phone, with police, ambulance, fire and a mechanic

## Building

    rustup target add x86_64-pc-windows-msvc
    cargo build --release --locked

Tests: `cargo test --lib --target <your host target>`. The source of the LMB loader is in
[Headhunter VI](https://github.com/Anonymize242/headhunter-vi/tree/main/lmb-loader).

## Credits and licence

GPL-3.0-or-later. Built with [VIper](https://gitlab.com/viper-mods-group/viper). It shares its code for finding and driving
vehicles with [Phone Dialer VI](https://github.com/Anonymize242/phone-dialer-vi).

No game files are included. Not affiliated with Rockstar Games or Take-Two Interactive.
