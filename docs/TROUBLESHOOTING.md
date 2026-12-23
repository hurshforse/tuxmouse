# Troubleshooting

Start with `tuxmousectl list` and `tuxmousectl info`. Both talk to the real mouse, so they show what
TuxMouse can see. Most problems come down to access (the udev rule), the mouse being asleep, the
tray host, or a feature the firmware does not support.

## Permission denied

Message: *"Permission denied opening /dev/hidrawN. The TuxMouse udev rule is missing or not active yet."*, followed by a hint to replug the mouse or run `sudo udevadm trigger --subsystem-match=hidraw --action=change` (from a source checkout, `scripts/install-udev.sh`).

The mouse's `hidraw` node is owned by root, and the rule that grants your user access is missing or
not active.

1. Check that the rule is installed as `70-tuxmouse.rules` in `/usr/lib/udev/rules.d/`,
   `/usr/local/lib/udev/rules.d/` or `/etc/udev/rules.d/`.
2. If it is missing, install it with `scripts/install-udev.sh` from a checkout, or with
   `sudo make install` (see [INSTALL.md](INSTALL.md)).
3. Reload udev and re-trigger the device:

   ```sh
   sudo udevadm control --reload
   sudo udevadm trigger --subsystem-match=hidraw --action=change
   ```

   or run `sudo make udev-reload` from a checkout.
4. Unplug and replug the mouse or the dongle. The access grant is applied when the device is added,
   so a reload alone may not be enough.
5. Run `tuxmousectl list`. It shows each `hidraw` node and whether you have access.

The rule uses `uaccess`, which needs systemd-logind and an active local seat. On a machine without a
seat, access is not granted. In that case, copy `70-tuxmouse.rules`, replace the `uaccess` tag with
`GROUP="<your group>", MODE="0660"`, and add your user to that group.

## Device not found

* Check that the device is present: `lsusb | grep 258a` should list `258a:002e` (wired) or
  `258a:002f` (2.4 GHz dongle).
* For the dongle, try a port directly on the computer, to rule out a hub or an extension cable.
* Run `tuxmousectl list`. If the device appears there but the app still shows the no-device page, the
  access problem above is the likely cause.
* Only the Redragon M811 RGB Pro with these two USB IDs is supported. Other Redragon models are not.

## Mouse is offline

Message in the app: *"The mouse is offline (asleep or switched off). Wake it and try again."*
`tuxmousectl` says: *"The mouse is offline (asleep or switched off). Move it or press a button to wake
it, then try again."*

The dongle is present, but the mouse is asleep or off. Move the mouse or press a button. The app keeps
the offline state until the mouse answers. While the mouse is offline the app polls about every 5 s.

## Tray icon is missing

* **KDE Plasma:** right-click the panel, choose **Edit Panel**, then **Add Widgets**, and make sure
  the **System Tray** is on the panel. Under the System Tray settings, check that TuxMouse is not
  hidden in the entries list. Then restart TuxMouse.
* **GNOME:** GNOME Shell has no tray. Install and enable the AppIndicator (KStatusNotifierItem) shell
  extension, then log out and back in.
* **Other desktops:** you need a StatusNotifierItem host (or a legacy X11 tray). Without one, the
  app does not show a tray icon.

Without a tray host, closing the window quits TuxMouse. The **Keep running in the system tray** switch
can still be turned on in the Device page (General), because the tray item exists even if no host
shows it. Check whether the icon shows before you rely on it.

Some states are hard to see at small sizes. At 16 px the `%` sign is dropped, and the charging bolt is
barely visible.

## Single instance and second launch

Only one TuxMouse runs per session. If you start it again, the second copy exits straight away
(about 45 ms in testing), and the first window is shown and raised. The first instance logs
"activated by a second launch".

If the second launch does nothing visible, check the first instance's window first, and then check the
logs. On a non-terminal stderr, Qt sends its logs to the journal. To see this line in a terminal, run:

```sh
QT_FORCE_STDERR_LOGGING=1 tuxmouse
```

## Start on login

* The entry is `$XDG_CONFIG_HOME/autostart/io.github.tuxmouse.TuxMouse.desktop` (or
  `~/.config/autostart/`). It is created when you turn **Start on login** on and removed when you turn
  it off.
* The entry runs `tuxmouse`, or the absolute path of the binary if `tuxmouse` is not in `PATH`. With
  **Start hidden in the tray** on, it passes `--minimized`.
* Check the file contents if login does not start TuxMouse. A file marked `Hidden=true` counts as off.

## Media keys

Media keys are sent in one of two ways, and only one works on Linux:

* **Works on Linux:** the key is sent as a keyboard usage (`21 00 <usage> 00`). Play/Pause, Stop,
  Previous, Next, Volume up, Volume down, Mute, the WWW keys, Search, Calculator and Refresh are in this
  group. Volume down has been tested on hardware.
* **Windows only:** Media player, Email, My computer and Web favorites. The firmware sends them as a
  consumer-control bitmap, which Linux ignores. Picking one in the app shows a "Windows only" warning.
  In `tuxmousectl`, `set button ... media:email` prints a warning and then applies the change.

A button set up with the vendor software may hold the vendor's consumer-bitmap code (`22 ..`), even for
a key from the first group. Linux ignores that form. The app shows it as *Vendor media code*, and
`tuxmousectl dump` shows "Vendor media code ... (not working on Linux)". Pick the media key again (or
run `set button ... media:<key>`) to rewrite it in a form Linux understands.

If a media key does nothing, check that the action is one of the keys that works on Linux. Then check
your desktop's media key handling, for example that nothing else is grabbing the key.

## The Off / On / Eco switch is not in the button list

The switch on the underside of the mouse sets Off, On or Eco. It is a power switch, not a button, so
TuxMouse does not list it and cannot reassign it. The other buttons keep their numbers. A profile saved
with a different action for this position still loads, and TuxMouse keeps the mouse's own value for it.

## Lighting

### An effect is missing

* **Colorful Tail, Stars Twinkle and Wave** are not offered. The firmware lights nothing for them.
* **Colorful Steady** is not offered in the app. It draws nothing on the mouse. `tuxmousectl` refuses it,
  even with `--experimental`.

### The lights are off

Check the underside switch first. In the **Eco** position the mouse turns all of its lights off, whatever
the lighting settings are. Set the switch to **On**. TuxMouse does not detect Eco.

### The wheel LED colour changes when I press DPI

That is by design. The wheel LED shows the colour of the **active DPI stage**, not a lighting effect.
Change the stage colours on the Performance page.

### I cannot give each light its own colour

The mouse has no known setting for this. A colour you choose applies to the side keys, logo and rear strip
together. The wheel shows the active DPI stage colour.

### Custom colours for Steady

Steady accepts any colour. Pick one of the quick colours in the app, or choose **Custom…** to pick any
colour. On the command line, give a hex colour or a name:

```sh
tuxmousectl set lighting steady --color '#ff286e'
```

A custom colour replaces the first colour in the mouse's colour list, which is red by default. Other
entries are not changed. Breathing accepts up to seven colours. Only one custom colour has been tested
on hardware.
See [PROTOCOL.md](PROTOCOL.md#63-steady-colour).

### Other lighting details

* Speed and brightness are 0 to 4, where the effect supports them. Steady has no speed setting.

## Macros are experimental

Onboard macros are not hardware-verified. The app does not write macro data until you turn on
**Enable Experimental Features** in the main menu. From the command line, pass `--experimental`:

```sh
tuxmousectl --experimental set button side1 macro:1:once
```

* `binding a button to a macro requires the experimental option` means the flag is missing.
* `runs macro N, but only M macro(s) exist` means no macro is stored in that slot. Create the macro on
  the Macros page first.
* `tuxmousectl dump` shows `Macros: none read` unless experimental features are on.

Per-application profiles are also Experimental. Only the rules are saved. Automatic switching is not
implemented yet, and the app says so.

## Settings did not change, or a change was refused

* `No changes: the mouse already has these settings.` means the mouse already matches.
* `Invalid configuration:` lists every rule that failed. Fix them and try again. Nothing is written when
  validation fails.
* `The mouse sent an unexpected reply (...).` means the mouse answered in a way TuxMouse did not expect.
  Read the configuration again and retry. If it keeps happening, report it (see below).
* `...; the mouse may be partly updated, re-read it before trying again` means the unexpected reply came while
  TuxMouse was checking a write that had already started. Some parts of the change, such as the general
  settings or a macro, may have reached the mouse while others did not. Read the configuration with
  `tuxmousectl dump` (or the app's pages), compare it with what you wanted, and set again anything still wrong.
* `refusing to write unobserved bytes` means a raw button code was not read from the device first. Set
  the button to a known action instead.

## Checking what TuxMouse sees

```sh
tuxmousectl list                      # supported devices, hidraw nodes, access
tuxmousectl info                      # model, connection, firmware id, battery, features
tuxmousectl dump                      # decoded configuration
tuxmousectl descriptor /dev/hidrawN   # report table, read from sysfs (no device I/O)
tuxmousectl probe /dev/hidrawN        # read-only protocol probe
```

`list`, `descriptor` and `probe` read real hidraw nodes. `--simulate` does not apply to them. Use the
node that `list` prints.

`probe` sends only read-only queries (identify, online state, battery, the general block and the button
matrix). It never writes configuration. `--macros` also reads the 20 macro slots, and `--save DIR`
stores each raw reply as a hex fixture in `DIR`.

## Debug logging

* App: `tuxmouse --debug` turns on verbose logging. Use `RUST_LOG` for finer control, for example
  `RUST_LOG=debug tuxmouse`.
* CLI: `tuxmousectl -v <command>` or `RUST_LOG=debug tuxmousectl <command>`.
* Raw HID traffic: `TUXMOUSE_TRACE_HID=1 RUST_LOG=trace tuxmouse` (or `tuxmousectl`). Every feature
  report sent and received is logged as hex. The output can be long, and it can show details about your
  setup. Check it before you share it.
* Qt messages in a terminal: `QT_FORCE_STDERR_LOGGING=1`. Without a terminal, use `journalctl --user`.

## Reporting a bug

Open an issue at the project repository and include:

1. Your Fedora version, your desktop (Plasma on Wayland or X11), and how you installed TuxMouse.
2. `tuxmousectl --version`.
3. The output of `tuxmousectl list`, `tuxmousectl info` and `tuxmousectl dump`.
4. The output of `tuxmousectl probe /dev/hidrawN` for the node that `list` shows.
5. Whether the mouse is connected by cable or by the dongle, and what you were doing.
6. If the problem involves the protocol, a `TUXMOUSE_TRACE_HID=1 RUST_LOG=trace` log of the failing
   action.

Do not include serial numbers or other personal data in the report.
