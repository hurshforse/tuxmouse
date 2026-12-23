// Buttons page: interactive mouse illustration, the assignment editor for
// the selected button and an accessible list of all buttons.
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard

PageScroll {
    id: page
    property var app        // Main window (state + backend)
    readonly property var backend: app.backend
    readonly property var cfg: app.cfg
    readonly property var modelInfo: app.modelInfo
    readonly property var catalog: app.statics.catalog
    // A slot that is not a button (the mode switch) shows the first one instead.
    readonly property int slot: {
        const i = Math.max(0, Math.min(app.selectedButton, modelInfo ? modelInfo.buttons.length - 1 : 0));
        return modelInfo && !modelInfo.buttons[i].assignable ? 0 : i;
    }
    readonly property var info: modelInfo ? modelInfo.buttons[slot] : null
    readonly property var spec: cfg ? cfg.buttons[slot] : null
    readonly property bool wide: columnWidth >= Kirigami.Units.gridUnit * 40

    function send(changes) {
        const s = Object.assign({}, page.spec, changes);
        backend.setButtonSpec(page.slot, JSON.stringify(s));
    }

    GridLayout {
        Layout.fillWidth: true
        columns: page.wide ? 2 : 1
        columnSpacing: Kirigami.Units.gridUnit
        rowSpacing: Kirigami.Units.largeSpacing

        // ---- illustration ----
        Rectangle {
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignTop
            Layout.preferredHeight: page.wide ? Kirigami.Units.gridUnit * 24 : Kirigami.Units.gridUnit * 22
            radius: Kirigami.Units.cornerRadius * 2
            color: Kirigami.Theme.alternateBackgroundColor
            border.width: 1
            border.color: Qt.rgba(Kirigami.Theme.textColor.r, Kirigami.Theme.textColor.g, Kirigami.Theme.textColor.b, 0.1)

            MouseIllustration {
                anchors.fill: parent
                anchors.margins: Kirigami.Units.smallSpacing
                anchors.bottomMargin: Kirigami.Units.gridUnit * 1.2
                backend: page.backend
                geom: page.app.statics.illustration
                cfg: page.cfg
                modelInfo: page.modelInfo
                selected: page.slot
                animate: true
                windowShown: page.app.windowShown
                onPicked: s => page.app.selectedButton = s
            }
            QQC2.Label {
                anchors.bottom: parent.bottom
                anchors.bottomMargin: Kirigami.Units.smallSpacing
                anchors.horizontalCenter: parent.horizontalCenter
                text: "Click a button on the mouse to change what it does"
                opacity: 0.6
                font: Kirigami.Theme.smallFont
            }
        }

        // ---- editor ----
        ColumnLayout {
            Layout.alignment: Qt.AlignTop
            Layout.fillWidth: !page.wide
            Layout.preferredWidth: page.wide ? Kirigami.Units.gridUnit * 21 : -1
            Layout.maximumWidth: page.wide ? Kirigami.Units.gridUnit * 21 : Number.POSITIVE_INFINITY
            spacing: Kirigami.Units.smallSpacing

            RowLayout {
                Layout.fillWidth: true
                spacing: Kirigami.Units.largeSpacing
                Rectangle {
                    implicitWidth: Kirigami.Units.gridUnit * 2
                    implicitHeight: implicitWidth
                    radius: Kirigami.Units.cornerRadius
                    color: Kirigami.Theme.highlightColor
                    QQC2.Label {
                        anchors.centerIn: parent
                        text: page.info ? page.info.badge : ""
                        color: Kirigami.Theme.highlightedTextColor
                        font.weight: Font.Bold
                    }
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 0
                    Kirigami.Heading {
                        Layout.fillWidth: true
                        level: 2
                        text: page.info ? page.info.name : ""
                        wrapMode: Text.Wrap
                    }
                    QQC2.Label {
                        Layout.fillWidth: true
                        textFormat: Text.PlainText
                        text: page.info && page.spec ? page.info.location + " · currently: " + page.spec.description : ""
                        wrapMode: Text.Wrap
                        opacity: 0.7
                    }
                }
            }

            SectionHeader { title: "Assignment" }
            Card {
                Combo {
                    text: "Type"
                    model: page.spec && page.spec.cat === "raw"
                           ? page.catalog.categories.concat([{ id: "raw", label: "Unknown (keep as is)" }])
                           : page.catalog.categories
                    textRole: "label"
                    selectedIndex: {
                        const cats = page.catalog.categories;
                        if (!page.spec) return 0;
                        if (page.spec.cat === "raw") return cats.length;
                        return Math.max(0, cats.findIndex(c => c.id === page.spec.cat));
                    }
                    onChosen: i => {
                        const c = model[i];
                        if (c && c.id !== "raw")
                            page.backend.setButtonCategory(page.slot, c.id);
                    }
                }
                FormCard.FormDelegateSeparator {}

                // Mouse button / scroll.
                Combo {
                    visible: page.spec && page.spec.cat === "mouse"
                    text: "Button"
                    model: page.catalog.mouse
                    selectedIndex: page.spec ? page.spec.mouse : 0
                    onChosen: i => page.send({ mouse: i })
                }
                // Keyboard shortcut.
                FormCard.AbstractFormDelegate {
                    visible: page.spec && page.spec.cat === "keyboard"
                    background: null
                    contentItem: ColumnLayout {
                        spacing: Kirigami.Units.smallSpacing
                        QQC2.Label { text: "Shortcut" }
                        KeyCaptureField {
                            Layout.fillWidth: true
                            backend: page.backend
                            slot: page.slot
                            mode: 0
                            chips: page.spec ? page.spec.chips : []
                        }
                    }
                }
                // Multimedia.
                Combo {
                    visible: page.spec && page.spec.cat === "media"
                    text: "Function"
                    model: page.catalog.media
                    textRole: "label"
                    selectedIndex: page.spec ? page.spec.media : 0
                    onChosen: i => page.send({ media: i })
                }
                FormRow {
                    visible: page.spec && page.spec.cat === "media" && !page.spec.mediaLinux
                    text: page.catalog.mediaWindowsOnly
                    textItem.wrapMode: Text.Wrap
                    textItem.color: Kirigami.Theme.neutralTextColor
                    leading: Kirigami.Icon { source: "dialog-warning"; implicitWidth: Kirigami.Units.iconSizes.smallMedium; implicitHeight: implicitWidth }
                }
                // DPI & polling.
                Combo {
                    visible: page.spec && page.spec.cat === "dpi"
                    text: "Function"
                    model: page.catalog.dpi
                    selectedIndex: page.spec ? page.spec.dpiFn : 0
                    onChosen: i => page.send({ dpiFn: i })
                }
                FormRow {
                    visible: page.spec && page.spec.cat === "dpi" && page.spec.dpiFn === 3
                    text: "Locked DPI"
                    description: "DPI used while the button is held"
                    trailing: QQC2.SpinBox {
                        from: page.modelInfo ? page.modelInfo.dpi.min : 50
                        to: page.modelInfo ? page.modelInfo.dpi.max : 26000
                        stepSize: page.modelInfo ? page.modelInfo.dpi.step : 50
                        editable: true
                        value: page.spec ? page.spec.lockDpi : 800
                        onValueModified: page.send({ lockDpi: value })
                    }
                }
                // Lighting.
                Combo {
                    visible: page.spec && page.spec.cat === "lighting"
                    text: "Function"
                    model: page.catalog.lighting
                    selectedIndex: page.spec ? page.spec.lightFn : 0
                    onChosen: i => page.send({ lightFn: i })
                }
                // Multi-click & fire.
                Combo {
                    visible: page.spec && page.spec.cat === "multiFire"
                    text: "Mode"
                    // Other click counts also show as "Double click": picking it sets 2.
                    reselect: true
                    model: page.catalog.multiModes
                    selectedIndex: page.spec ? page.spec.multiMode : 0
                    onChosen: i => page.send({ multiMode: i, count: i >= 2 ? Math.max(2, page.spec.count) : page.spec.count })
                }
                Combo {
                    visible: page.spec && page.spec.cat === "multiFire" && page.spec.multiMode !== 3
                    text: "Button"
                    model: page.catalog.multiButtons
                    selectedIndex: page.spec ? page.spec.button : 0
                    onChosen: i => page.send({ button: i })
                }
                FormCard.AbstractFormDelegate {
                    visible: page.spec && page.spec.cat === "multiFire" && page.spec.multiMode === 3
                    background: null
                    contentItem: ColumnLayout {
                        spacing: Kirigami.Units.smallSpacing
                        QQC2.Label { text: "Key" }
                        KeyCaptureField {
                            Layout.fillWidth: true
                            backend: page.backend
                            slot: page.slot
                            mode: 1
                            chips: page.spec ? [page.spec.keyName] : []
                        }
                    }
                }
                FormRow {
                    visible: page.spec && page.spec.cat === "multiFire" && page.spec.multiMode >= 2
                    text: "Repeats"
                    trailing: QQC2.SpinBox {
                        from: 1; to: 255
                        editable: true
                        value: page.spec ? page.spec.count : 3
                        onValueModified: page.send({ count: value })
                    }
                }
                FormRow {
                    visible: page.spec && page.spec.cat === "multiFire"
                    text: "Interval (ms)"
                    description: "Pause between the generated presses"
                    trailing: QQC2.SpinBox {
                        from: 1; to: 255
                        editable: true
                        value: page.spec ? page.spec.interval : 50
                        onValueModified: page.send({ interval: value })
                    }
                }
                // Macro.
                FormRow {
                    visible: page.spec && page.spec.cat === "macro" && !page.backend.experimental
                    text: "Experimental"
                    description: "Onboard macros are not hardware-verified yet. Enable experimental features in the main menu to write them."
                    descriptionItem.wrapMode: Text.Wrap
                    leading: Kirigami.Icon { source: "dialog-warning"; implicitWidth: Kirigami.Units.iconSizes.smallMedium; implicitHeight: implicitWidth }
                }
                FormRow {
                        clickable: true
                    visible: page.spec && page.spec.cat === "macro" && page.cfg.macros.length === 0
                    text: "No macros yet"
                    description: "Create one on the Macros page first"
                    icon.name: "media-record"
                    onClicked: page.app.page = "macros"
                }
                Combo {
                    visible: page.spec && page.spec.cat === "macro" && page.cfg.macros.length > 0
                    text: "Macro"
                    model: page.cfg ? page.cfg.macros.map(m => page.app.plain(m.name)) : []
                    selectedIndex: !page.spec ? 0 : page.spec.macroSlot < model.length ? page.spec.macroSlot : -1
                    onChosen: i => page.send({ macroSlot: i })
                }
                Combo {
                    visible: page.spec && page.spec.cat === "macro" && page.cfg.macros.length > 0
                    text: "Playback"
                    model: page.catalog.repeatModes
                    selectedIndex: page.spec ? page.spec.repeatMode : 0
                    onChosen: i => page.send({ repeatMode: i, times: 3 })
                }
                FormRow {
                    visible: page.spec && page.spec.cat === "macro" && page.cfg.macros.length > 0 && page.spec.repeatMode === 1
                    text: "Times"
                    trailing: QQC2.SpinBox {
                        from: 2; to: 255
                        editable: true
                        value: page.spec ? page.spec.times : 3
                        onValueModified: page.send({ times: value })
                    }
                }
                // Disabled / unknown.
                FormRow {
                    visible: page.spec && page.spec.cat === "disabled"
                    text: "This button does nothing"
                }
                FormRow {
                    visible: page.spec && page.spec.cat === "raw"
                    text: page.spec ? page.spec.rawTitle : ""
                    description: page.spec ? page.spec.rawNote : ""
                    descriptionItem.wrapMode: Text.Wrap
                    leading: Kirigami.Icon { source: "dialog-question"; implicitWidth: Kirigami.Units.iconSizes.smallMedium; implicitHeight: implicitWidth }
                }
            }

            Card {
                Layout.topMargin: Kirigami.Units.largeSpacing
                FormRow {
                    text: "Factory default"
                    description: page.info ? page.info.defaultAction : ""
                    trailing: QQC2.Button {
                        text: "Restore"
                        icon.name: "edit-undo"
                        onClicked: page.backend.restoreButtonDefault(page.slot)
                    }
                }
            }
        }
    }

    // ---- all buttons ----
    SectionHeader {
        title: "All Buttons"
        Layout.topMargin: Kirigami.Units.gridUnit
    }
    Card {
        Repeater {
            model: page.modelInfo ? page.modelInfo.buttons.filter(b => b.assignable) : []
            delegate: FormRow {
                        clickable: true
                required property var modelData
                readonly property int index: modelData.slot
                text: modelData.name
                description: page.cfg && page.cfg.buttons[index] ? page.cfg.buttons[index].description : ""
                highlighted: index === page.slot
                leading: Rectangle {
                    implicitWidth: Kirigami.Units.gridUnit * 1.5
                    implicitHeight: implicitWidth
                    radius: Kirigami.Units.cornerRadius
                    color: index === page.slot ? Kirigami.Theme.highlightColor : Kirigami.Theme.alternateBackgroundColor
                    border.width: 1
                    border.color: Qt.rgba(Kirigami.Theme.textColor.r, Kirigami.Theme.textColor.g, Kirigami.Theme.textColor.b, 0.2)
                    QQC2.Label {
                        anchors.centerIn: parent
                        text: modelData.badge
                        font.weight: Font.Bold
                        color: index === page.slot ? Kirigami.Theme.highlightedTextColor : Kirigami.Theme.textColor
                    }
                }
                trailing: QQC2.Label {
                    text: modelData.location
                    opacity: 0.6
                    font: Kirigami.Theme.smallFont
                }
                onClicked: page.app.selectedButton = index
            }
        }
    }
}
