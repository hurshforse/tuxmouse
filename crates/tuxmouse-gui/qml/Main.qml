// TuxMouse main window: device header, page navigation (sidebar when wide,
// bottom tab bar when narrow), the six pages, the unsaved-changes bar,
// dialogs, the status / active-stage polling timers and the system-tray
// glue (close to tray, start minimized, quit with unsaved changes). The tray
// item itself is the C++ `tray` context property (cpp/tray.h).
import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import QtQuick.Controls as QQC2
import QtQuick.Dialogs as Dialogs
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard
import io.github.tuxmouse

Kirigami.ApplicationWindow {
    id: root

    readonly property var initialSize: {
        const m = /^(\d+)x(\d+)$/.exec(backend.initialSize);
        return m ? [parseInt(m[1]), parseInt(m[2])] : [1240, 820];
    }
    width: initialSize[0]
    height: initialSize[1]
    minimumWidth: 360
    minimumHeight: 420
    // Shown from Component.onCompleted (not when starting minimized).
    visible: false
    title: backend.modelName.length > 0 ? backend.modelName + " — TuxMouse" : "TuxMouse"

    // ---- state shared with the pages ----
    readonly property alias backend: backendObject
    readonly property var cfg: JSON.parse(backend.configJson)
    readonly property var modelInfo: JSON.parse(backend.modelJson)
    readonly property var stat: JSON.parse(backend.statusJson)
    readonly property var prof: JSON.parse(backend.profilesJson)
    readonly property var statics: JSON.parse(backend.staticJson)
    property int selectedButton: backend.initialButton
    property string page: backend.initialPage.length > 0 ? backend.initialPage : "buttons"
    readonly property bool windowShown: visible && visibility !== Window.Minimized && visibility !== Window.Hidden
    readonly property bool wide: width >= Kirigami.Units.gridUnit * 46
    readonly property bool onDevice: backend.connected

    readonly property var pages: [
        { id: "buttons", title: "Buttons", icon: "input-mouse" },
        { id: "performance", title: "Performance", icon: "speedometer" },
        { id: "lighting", title: "Lighting", icon: "lighttable" },
        { id: "macros", title: "Macros", icon: "media-record" },
        { id: "profiles", title: "Profiles", icon: "bookmarks" },
        { id: "device", title: "Device", icon: "documentinfo" }
    ]
    readonly property int pageIndex: Math.max(0, pages.findIndex(p => p.id === page))

    Backend {
        id: backendObject
        onToast: message => root.showPassiveNotification(root.plain(message), message.length > 80 ? 8000 : 3500)
    }

    // The dongle sends no notification for DPI changes: poll the active stage
    // while the window is shown (never while minimised or hidden).
    Timer {
        interval: 1500
        repeat: true
        running: root.onDevice && root.windowShown
        onTriggered: backend.pollStage()
    }
    // Battery / link status, also while hidden in the tray (the icon shows
    // the battery): every 5 s while hidden, 3.75 s while shown, and 2.5 s
    // while shown with the mouse asleep. Polling does not keep the mouse awake.
    // Also runs while the mouse is asleep: the worker re-reads everything as
    // soon as a status poll finds it online again.
    Timer {
        interval: !root.windowShown ? 5000 : backend.link === "offline" ? 2500 : 3750
        repeat: true
        running: backend.modelName.length > 0
        onTriggered: backend.pollStatus()
    }

    Component.onCompleted: {
        backend.start();
        // --minimized (autostart): only the tray icon, if a tray shows it.
        if (!(backend.startMinimized && tray.hostAvailable()))
            root.showWindow();
    }

    // ---- system tray ----
    property bool quitting: false
    property bool quitAfterApply: false

    function showWindow() {
        tray.raiseWindow(root);
        backend.refreshAutostart();
    }
    function hideWindow() {
        root.hide();
    }
    // Quit for real (tray menu, or closing without a tray): asks about
    // unsaved changes first.
    function requestQuit() {
        // Also while the mouse sleeps: the edits are kept in memory.
        if (backend.dirty) {
            if (!root.windowShown)
                root.showWindow();
            quitDialog.open();
            return;
        }
        root.reallyQuit();
    }
    function reallyQuit() {
        root.quitting = true;
        backend.shutdown();
        Qt.quit();
    }
    // "Apply" in the quit prompt: quit once the mouse confirmed the write.
    function checkApplyQuit() {
        if (!root.quitAfterApply || backend.busy)
            return;
        root.quitAfterApply = false;
        if (!backend.dirty)
            root.reallyQuit();
        else if (!root.onDevice)
            quitDialog.open(); // lost the mouse meanwhile: offer Discard again
    }
    Connections {
        target: backend
        function onBusyChanged() { root.checkApplyQuit(); }
    }
    Timer {
        // Apply refused before reaching the mouse (no busy phase): give up.
        id: applyQuitTimeout
        interval: 3000
        onTriggered: root.checkApplyQuit()
    }

    onClosing: close => {
        if (root.quitting)
            return;
        if (backend.closeToTray && tray.hostAvailable()) {
            // Keep running (unsaved edits stay in memory).
            close.accepted = false;
            root.hideWindow();
            if (!backend.trayNoticeShown) {
                tray.showMessage("TuxMouse", "TuxMouse is still running in the system tray.");
                backend.markTrayNoticeShown();
            }
            return;
        }
        close.accepted = false;
        root.requestQuit();
    }

    Shortcut {
        sequences: [StandardKey.Quit]
        onActivated: root.requestQuit()
    }
    Binding { target: tray; property: "windowShown"; value: root.windowShown }
    Binding { target: tray; property: "autostart"; value: backend.autostart }
    Connections {
        target: tray
        function onActivateRequested() {
            if (root.windowShown)
                root.hideWindow();
            else
                root.showWindow();
        }
        function onShowRequested() { root.showWindow(); }
        function onHideRequested() { root.hideWindow(); }
        // Push the result back: a refused write does not change
        // backend.autostart, so the Binding above would not fire.
        function onAutostartToggled(on) {
            backend.changeAutostart(on);
            tray.autostart = backend.autostart;
        }
        function onMenuAboutToShow() {
            backend.refreshAutostart();
            tray.autostart = backend.autostart;
        }
        function onQuitRequested() { root.requestQuit(); }
    }
    Connections {
        target: Qt.application
        function onAboutToQuit() { backend.shutdown(); }
    }

    Kirigami.PromptDialog {
        id: quitDialog
        title: root.onDevice ? "Apply Changes Before Quitting?" : "Discard Unsaved Changes?"
        subtitle: root.onDevice
                  ? "The mouse still has the old settings. Unsaved changes are lost when TuxMouse quits."
                  : "The mouse is asleep or disconnected, so the changes cannot be applied now. They are lost when TuxMouse quits."
        standardButtons: Kirigami.Dialog.NoButton
        customFooterActions: [
            Kirigami.Action {
                text: "Apply"
                icon.name: "dialog-ok-apply"
                visible: root.onDevice
                onTriggered: {
                    quitDialog.close();
                    root.quitAfterApply = true;
                    backend.apply();
                    // Nothing had to be written: no busy phase will follow.
                    if (backend.dirty)
                        applyQuitTimeout.restart();
                    else
                        root.reallyQuit();
                }
            },
            Kirigami.Action {
                text: "Discard"
                icon.name: "edit-delete-remove"
                onTriggered: {
                    quitDialog.close();
                    root.reallyQuit();
                }
            },
            Kirigami.Action {
                text: "Cancel"
                icon.name: "dialog-cancel"
                onTriggered: quitDialog.close()
            }
        ]
    }

    // ---- helpers used by the pages ----
    property var colorCallback: null
    function pickColor(current, title, callback) {
        colorCallback = callback;
        colorDialog.title = title;
        colorDialog.selectedColor = current;
        colorDialog.open();
    }
    Dialogs.ColorDialog {
        id: colorDialog
        onAccepted: {
            const c = selectedColor;
            const hex = "#" + [c.r, c.g, c.b].map(v => Math.round(v * 255).toString(16).padStart(2, "0")).join("");
            if (root.colorCallback)
                root.colorCallback(hex);
        }
    }

    property var nameCallback: null
    function askName(title, initial, okText, callback) {
        nameCallback = callback;
        nameDialog.title = title;
        nameField.text = initial;
        nameOk.text = okText;
        nameDialog.open();
        nameField.selectAll();
        nameField.forceActiveFocus();
    }
    Kirigami.Dialog {
        id: nameDialog
        padding: Kirigami.Units.largeSpacing
        preferredWidth: Kirigami.Units.gridUnit * 20
        standardButtons: Kirigami.Dialog.NoButton
        function accept() {
            const t = nameField.text.trim();
            if (t.length > 0 && root.nameCallback)
                root.nameCallback(t);
            close();
        }
        customFooterActions: [
            Kirigami.Action {
                id: nameOk
                icon.name: "dialog-ok"
                enabled: nameField.text.trim().length > 0
                onTriggered: nameDialog.accept()
            },
            Kirigami.Action {
                text: "Cancel"
                icon.name: "dialog-cancel"
                onTriggered: nameDialog.close()
            }
        ]
        QQC2.TextField {
            id: nameField
            Layout.fillWidth: true
            onAccepted: nameDialog.accept()
        }
    }

    // For labels whose textFormat cannot be set: a zero-width space after "<"
    // keeps Qt from treating names out of profile files as rich text.
    function plain(text) { return text.replace(/</g, "<\u200b"); }

    property var confirmCallback: null
    function confirm(title, text, okText, okIcon, callback) {
        confirmCallback = callback;
        confirmDialog.title = title;
        confirmDialog.subtitle = plain(text);
        confirmOk.text = okText;
        confirmOk.icon.name = okIcon;
        confirmDialog.open();
    }
    Kirigami.PromptDialog {
        id: confirmDialog
        standardButtons: Kirigami.Dialog.NoButton
        customFooterActions: [
            Kirigami.Action {
                id: confirmOk
                onTriggered: {
                    confirmDialog.close();
                    if (root.confirmCallback)
                        root.confirmCallback();
                }
            },
            Kirigami.Action {
                text: "Cancel"
                icon.name: "dialog-cancel"
                onTriggered: confirmDialog.close()
            }
        ]
    }

    function factoryReset() {
        confirm("Reset the Mouse to Factory Defaults?",
                "All button assignments, DPI stages, lighting and onboard macros of the current connection mode are erased. This cannot be undone.",
                "Factory Reset", "edit-reset", () => backend.factoryReset());
    }

    function showAbout() {
        pageStack.layers.push(aboutComponent);
    }
    Component {
        id: aboutComponent
        FormCard.AboutPage {
            aboutData: {
                "displayName": "TuxMouse",
                "productName": "tuxmouse",
                "componentName": "tuxmouse",
                "shortDescription": "Configure your gaming mouse on Linux: buttons, DPI, lighting, macros and profiles — no Wine, no daemon.",
                "homepage": "",
                "bugAddress": "",
                "version": backend.version,
                "otherText": "Redragon is a trademark of its respective owner. TuxMouse is not affiliated with or endorsed by the manufacturer. Logo: original artwork, CC-BY-SA-4.0.",
                "authors": [{ "name": "The TuxMouse contributors", "task": "", "emailAddress": "", "webAddress": "", "ocsUsername": "" }],
                "credits": [],
                "releases": [],
                "translators": [],
                "licenses": [{ "name": "GNU General Public License v3.0 or later", "text": "This program is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version.\n\nThis program is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU General Public License for more details.", "spdx": "GPL-3.0-or-later" }],
                "copyrightStatement": "© The TuxMouse contributors",
                "desktopFileName": "io.github.tuxmouse.TuxMouse"
            }
        }
    }

    // ---- main menu ----
    QQC2.Menu {
        id: mainMenu
        QQC2.Menu {
            title: "Theme"
            icon.name: "color-management"
            QQC2.ActionGroup { id: themeGroup }
            Repeater {
                model: [{ id: "system", label: "Follow System" }, { id: "light", label: "Light" }, { id: "dark", label: "Dark" }]
                delegate: QQC2.MenuItem {
                    required property var modelData
                    text: modelData.label
                    checkable: true
                    autoExclusive: true
                    checked: backend.theme === modelData.id
                    onTriggered: backend.chooseTheme(modelData.id)
                }
            }
        }
        QQC2.MenuSeparator {}
        QQC2.MenuItem {
            text: "Keep Running in System Tray"
            icon.name: "window-minimize"
            checkable: true
            checked: backend.closeToTray
            enabled: tray.enabled
            onTriggered: backend.changeCloseToTray(checked)
        }
        QQC2.MenuItem {
            text: "Start on Login"
            icon.name: "system-run"
            checkable: true
            checked: backend.autostart
            onTriggered: {
                backend.changeAutostart(checked);
                checked = Qt.binding(() => backend.autostart);
            }
        }
        QQC2.MenuSeparator {}
        QQC2.MenuItem {
            text: "Enable Experimental Features"
            icon.name: "flag"
            checkable: true
            checked: backend.experimental
            onTriggered: backend.enableExperimental(checked)
        }
        QQC2.MenuItem {
            text: "Re-read From Mouse"
            icon.name: "view-refresh"
            enabled: root.onDevice
            onTriggered: backend.refresh()
        }
        QQC2.MenuItem {
            text: "Factory Reset…"
            icon.name: "edit-reset"
            enabled: root.onDevice
            onTriggered: root.factoryReset()
        }
        QQC2.MenuSeparator {}
        QQC2.MenuItem {
            text: "Diagnostics"
            icon.name: "documentinfo"
            enabled: root.onDevice
            onTriggered: root.page = "device"
        }
        QQC2.MenuItem {
            text: "About TuxMouse"
            icon.name: "help-about"
            onTriggered: root.showAbout()
        }
        QQC2.MenuSeparator {}
        QQC2.MenuItem {
            text: "Quit"
            icon.name: "application-exit"
            onTriggered: root.requestQuit()
        }
    }

    pageStack.globalToolBar.style: Kirigami.ApplicationHeaderStyle.None
    pageStack.initialPage: Kirigami.Page {
        id: mainPage
        padding: 0
        globalToolBarStyle: Kirigami.ApplicationHeaderStyle.None
        title: "TuxMouse"

        header: DeviceHeader {
            app: root
            onMenuRequested: button => mainMenu.popup(button, 0, button.height)
        }

        RowLayout {
            anchors.fill: parent
            spacing: 0

            // Sidebar (wide windows).
            Rectangle {
                Layout.fillHeight: true
                Layout.preferredWidth: Kirigami.Units.gridUnit * 11
                visible: root.wide && root.onDevice
                color: Kirigami.Theme.backgroundColor
                Kirigami.Theme.colorSet: Kirigami.Theme.View
                Kirigami.Theme.inherit: false

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: Kirigami.Units.smallSpacing
                    anchors.topMargin: Kirigami.Units.largeSpacing
                    spacing: 2
                    Repeater {
                        model: root.pages
                        delegate: QQC2.ItemDelegate {
                            required property var modelData
                            required property int index
                            Layout.fillWidth: true
                            text: modelData.title
                            icon.name: modelData.icon
                            highlighted: root.pageIndex === index
                            onClicked: root.page = modelData.id
                            Accessible.role: Accessible.PageTab
                        }
                    }
                    Item { Layout.fillHeight: true }
                    QQC2.Label {
                        Layout.fillWidth: true
                        Layout.margins: Kirigami.Units.smallSpacing
                        text: "TuxMouse " + backend.version
                        opacity: 0.5
                        font: Kirigami.Theme.smallFont
                        horizontalAlignment: Text.AlignHCenter
                    }
                }
                Kirigami.Separator {
                    anchors { top: parent.top; bottom: parent.bottom; right: parent.right }
                }
            }

            StackLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                currentIndex: root.onDevice ? root.pageIndex : 6

                ButtonsPage { app: root }
                PerformancePage { app: root }
                LightingPage { app: root }
                MacrosPage { app: root }
                ProfilesPage { app: root }
                DevicePage { app: root }
                NoDevicePage { app: root }
            }
        }

        footer: ColumnLayout {
            spacing: 0
            DirtyBar {
                Layout.fillWidth: true
                app: root
                visible: backend.dirty && root.onDevice
            }
            Kirigami.NavigationTabBar {
                Layout.fillWidth: true
                visible: !root.wide && root.onDevice
                actions: [
                    Kirigami.Action {
                        text: "Buttons"
                        icon.name: "input-mouse"
                        checked: root.page === "buttons"
                        onTriggered: root.page = "buttons"
                    },
                    Kirigami.Action {
                        text: "DPI"
                        icon.name: "speedometer"
                        checked: root.page === "performance"
                        onTriggered: root.page = "performance"
                    },
                    Kirigami.Action {
                        text: "Lighting"
                        icon.name: "lighttable"
                        checked: root.page === "lighting"
                        onTriggered: root.page = "lighting"
                    },
                    Kirigami.Action {
                        text: "Macros"
                        icon.name: "media-record"
                        checked: root.page === "macros"
                        onTriggered: root.page = "macros"
                    },
                    Kirigami.Action {
                        text: "Profiles"
                        icon.name: "bookmarks"
                        checked: root.page === "profiles"
                        onTriggered: root.page = "profiles"
                    },
                    Kirigami.Action {
                        text: "Device"
                        icon.name: "documentinfo"
                        checked: root.page === "device"
                        onTriggered: root.page = "device"
                    }
                ]
            }
        }
    }

    // ---- headless screenshots (development aid, see main.rs) ----
    property var shotQueue: []
    Timer {
        id: shotTimer
        interval: 900
        repeat: true
        running: backend.screenshotDir.length > 0
        onTriggered: {
            if (root.shotQueue.length === 0) {
                if (!root.onDevice && backend.link !== "nodevice")
                    return; // still connecting
                if (!root.onDevice) {
                    // No device (e.g. TUXMOUSE_GUI_FAKE=nodevice): one shot per theme.
                    root.shotQueue = ["theme:light", "shot:nodevice_light", "theme:dark", "shot:nodevice_dark", "quit"];
                } else {
                    let q = ["page:buttons", "shot:system_initial"];
                    for (const t of ["light", "dark"]) {
                        q.push("size:1240x820", "theme:" + t);
                        for (const p of root.pages)
                            q.push("page:" + p.id, "shot:" + p.id + "_" + t);
                        q.push("size:420x820");
                        for (const p of ["buttons", "performance", "lighting", "macros"])
                            q.push("page:" + p, "shot:" + p + "_" + t + "_narrow");
                    }
                    // Live DPI: press the simulated mouse's DPI button; the
                    // stage poll must update header, Performance page and wheel.
                    q.push("size:1240x820", "theme:light", "page:performance", "simstage:2", "wait", "wait", "wait",
                           "shot:stage_live_light", "page:buttons", "shot:stage_live_buttons_light",
                           "simstage:0", "wait", "wait",
                           // Back to the system theme after forcing one.
                           "theme:system", "page:buttons", "shot:system_before", "theme:dark", "wait", "theme:system",
                           "page:buttons", "shot:system_after",
                           // Whole Device page (incl. the General settings).
                           "size:1240x1500", "theme:light", "page:device", "shot:device_full_light",
                           "size:1240x820", "about", "shot:about_light", "quit");
                    root.shotQueue = q;
                }
            }
            // Run actions until the next screenshot (renders settle in between).
            while (root.shotQueue.length > 0) {
                const a = root.shotQueue.shift();
                const [kind, arg] = a.split(":");
                if (kind === "theme") backend.chooseTheme(arg);
                else if (kind === "page") root.page = arg;
                else if (kind === "size") { const s = arg.split("x"); root.width = parseInt(s[0]); root.height = parseInt(s[1]); }
                else if (kind === "about") root.showAbout();
                else if (kind === "simstage") { console.warn("sim DPI press", arg, backend.simPressDpiStage(parseInt(arg))); return; }
                else if (kind === "wait") { console.warn("active stage", backend.activeStage, "dpi", backend.activeDpi, "dirty", backend.dirty); return; }
                else if (kind === "quit") { Qt.quit(); return; }
                else if (kind === "shot") {
                    const path = backend.screenshotDir + "/qt_" + arg + ".png";
                    console.warn("screenshot", path, backend.saveScreenshot(path));
                    return;
                }
                if (kind === "page" || kind === "theme" || kind === "size" || kind === "about")
                    if (root.shotQueue.length > 0 && root.shotQueue[0].startsWith("shot:"))
                        return; // let it render first
            }
        }
    }
}
