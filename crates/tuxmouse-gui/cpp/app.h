// Small Qt helpers for the Rust side: application start-up (QApplication,
// Qt Quick Controls style, icon theme), palette overrides, clipboard,
// window screenshots and URL conversion.
#pragma once
#include <cstdint>
#include "rust/cxx.h"

// Runs the application (blocks until it quits). Returns the exit code.
// `tray`: show the status notifier item; `single_instance`: register the
// unique D-Bus service (a second launch activates this one).
int tuxmouse_run_app(bool tray, bool single_instance);
// Updates the tray icon, its menu info line and tooltip (see src/tray.rs).
void tuxmouse_tray_update(rust::Str text, int32_t level, bool charging, int32_t dim, rust::Str info,
                          rust::Str title, rust::Str subtitle);
// Development aid: renders the tray icon states (JSON list of
// {name,text,level,charging,dim}) into <dir>/tray_*.png plus tray_sheet.png.
bool tuxmouse_render_tray_icons(rust::Str dir, rust::Str specs_json);
// Forces a KDE colour scheme (path + palette entries flattened as
// group, role, 0xRRGGBB triples); an empty path restores the system theme.
void tuxmouse_apply_scheme(rust::Str scheme_path, rust::Slice<const uint32_t> entries);
void tuxmouse_set_clipboard(rust::Str text);
// Saves an image of the first visible Qt Quick window.
bool tuxmouse_grab_window(rust::Str path);
// "file:///a%20b" -> "/a b" (empty if not a local file).
rust::String tuxmouse_local_file(rust::Str url);
rust::String tuxmouse_time_hms();
rust::String tuxmouse_toolkit_version();
rust::String tuxmouse_quick_style();
