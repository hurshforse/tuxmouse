# TuxMouse Flatpak

Manifest: `io.github.tuxmouse.TuxMouse.yml` (GNOME runtime 49, `rust-stable` SDK
extension).

## Host udev rule is required

A Flatpak sandbox cannot install udev rules. `--device=all` only exposes the
`/dev` nodes the host already allows; the **host** must grant your user access
to the mouse's `hidraw` node. Install the rule on the host once:

    sudo install -Dm644 data/udev/70-tuxmouse.rules /etc/udev/rules.d/70-tuxmouse.rules
    sudo udevadm control --reload
    sudo udevadm trigger --subsystem-match=hidraw --action=change

(or run `scripts/install-udev.sh` from a checkout). The rule is also installed
inside the Flatpak at `/app/share/tuxmouse/udev/70-tuxmouse.rules`; copy it out
with:

    flatpak run --command=cat io.github.tuxmouse.TuxMouse /app/share/tuxmouse/udev/70-tuxmouse.rules | sudo tee /etc/udev/rules.d/70-tuxmouse.rules

Then replug the mouse or dongle.

## cargo-sources.json

Flatpak builds are offline, so crate sources are generated from `Cargo.lock`
with [flatpak-cargo-generator](https://github.com/flatpak/flatpak-builder-tools/tree/master/cargo):

    python3 flatpak-cargo-generator.py ../../Cargo.lock -o cargo-sources.json

Regenerate it whenever `Cargo.lock` changes. `cargo-sources.json` is not
committed yet.

## Build

    flatpak install flathub org.gnome.Platform//49 org.gnome.Sdk//49 \
        org.freedesktop.Sdk.Extension.rust-stable//25.08
    flatpak-builder --user --install --force-clean build-dir io.github.tuxmouse.TuxMouse.yml
    flatpak run io.github.tuxmouse.TuxMouse
