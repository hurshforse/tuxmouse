// Macros page: onboard macro list and event editor with live recording.
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard

PageScroll {
    id: page
    property var app
    readonly property var backend: app.backend
    readonly property var cfg: app.cfg
    readonly property var macros: cfg ? cfg.macros : []
    readonly property int maxMacros: app.modelInfo ? app.modelInfo.maxMacros : 0
    readonly property int maxEvents: app.modelInfo ? app.modelInfo.maxMacroEvents : 0
    property int selected: 0
    readonly property int current: Math.min(selected, macros.length - 1)
    readonly property var mac: current >= 0 ? macros[current] : null
    readonly property bool recording: backend.recordingMacro >= 0
    readonly property bool wide: columnWidth >= Kirigami.Units.gridUnit * 38

    onVisibleChanged: if (!visible && recording) backend.recordStop()

    function create() {
        const i = backend.addMacro();
        if (i >= 0)
            selected = i;
    }

    // No inline `actions`: Kirigami's InlineMessage moves them below the
    // text depending on the text's line count, which depends on where they
    // are (a binding loop that hides the text under the button at narrow
    // widths). The button sits under the message instead.
    Kirigami.InlineMessage {
        Layout.fillWidth: true
        visible: !page.backend.experimental
        type: Kirigami.MessageType.Warning
        text: "Writing macros to the mouse is experimental. Enable experimental features to apply them."
    }
    QQC2.Button {
        Layout.alignment: Qt.AlignRight
        Layout.topMargin: -Kirigami.Units.smallSpacing
        visible: !page.backend.experimental
        text: "Enable Experimental Features"
        icon.name: "flag"
        onClicked: page.backend.enableExperimental(true)
    }

    // Empty state.
    Kirigami.PlaceholderMessage {
        Layout.fillWidth: true
        Layout.topMargin: Kirigami.Units.gridUnit * 3
        visible: page.macros.length === 0
        icon.name: "media-playlist-repeat"
        text: "No Macros"
        explanation: "Macros replay key presses, mouse clicks and pauses. The mouse stores up to " + page.maxMacros + "."
        helpfulAction: Kirigami.Action {
            text: "Create Macro"
            icon.name: "list-add"
            onTriggered: page.create()
        }
    }

    GridLayout {
        Layout.fillWidth: true
        visible: page.macros.length > 0
        columns: page.wide ? 2 : 1
        columnSpacing: Kirigami.Units.gridUnit
        rowSpacing: Kirigami.Units.largeSpacing

        // ---- list ----
        ColumnLayout {
            Layout.alignment: Qt.AlignTop
            Layout.preferredWidth: page.wide ? Kirigami.Units.gridUnit * 15 : -1
            Layout.maximumWidth: page.wide ? Kirigami.Units.gridUnit * 15 : Number.POSITIVE_INFINITY
            Layout.fillWidth: !page.wide
            spacing: Kirigami.Units.smallSpacing
            SectionHeader {
                title: "Macros"
                description: page.macros.length + " of " + page.maxMacros
                QQC2.Button {
                    text: "New"
                    icon.name: "list-add"
                    enabled: page.macros.length < page.maxMacros
                    onClicked: page.create()
                }
            }
            Card {
                Repeater {
                    model: page.macros
                    delegate: FormRow {
                        clickable: true
                        required property var modelData
                        required property int index
                        text: modelData.name
                        description: modelData.events.length + " events"
                        icon.name: "media-playlist-repeat"
                        highlighted: index === page.current
                        onClicked: {
                            if (page.recording) page.backend.recordStop();
                            page.selected = index;
                        }
                    }
                }
            }
        }

        // ---- editor ----
        ColumnLayout {
            Layout.alignment: Qt.AlignTop
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing
            visible: !!page.mac

            SectionHeader { title: "Macro" }
            Card {
                FormCard.AbstractFormDelegate {
                    background: null
                    contentItem: RowLayout {
                        spacing: Kirigami.Units.largeSpacing
                        QQC2.Label { text: "Name" }
                        QQC2.TextField {
                            id: nameField
                            Layout.fillWidth: true
                            text: page.mac ? page.mac.name : ""
                            onTextEdited: page.backend.renameMacro(page.current, text)
                            Accessible.name: "Macro name"
                        }
                        QQC2.Button {
                            icon.name: "edit-delete"
                            text: "Delete"
                            display: page.wide ? QQC2.AbstractButton.TextBesideIcon : QQC2.AbstractButton.IconOnly
                            onClicked: page.backend.deleteMacro(page.current)
                            QQC2.ToolTip.visible: hovered && display === QQC2.AbstractButton.IconOnly
                            QQC2.ToolTip.text: "Delete macro"
                            Accessible.name: "Delete macro"
                        }
                    }
                }
            }

            SectionHeader { title: "Recording" }
            Card {
                FormRow {
                    text: "Record keystrokes"
                    description: page.recording ? "Recording… type now; real pauses are recorded. Esc stops."
                                                : "Type inside this window; real pauses are recorded. Esc stops."
                    descriptionItem.wrapMode: Text.Wrap
                    descriptionItem.color: page.recording ? Kirigami.Theme.negativeTextColor : Kirigami.Theme.disabledTextColor
                    trailing: QQC2.Button {
                        focusPolicy: Qt.NoFocus
                        text: page.recording ? "Stop" : "Record"
                        icon.name: page.recording ? "media-playback-stop" : "media-record"
                        icon.color: page.recording ? Kirigami.Theme.negativeTextColor : "transparent"
                        onClicked: {
                            if (page.recording) {
                                page.backend.recordStop();
                            } else {
                                page.backend.recordStart(page.current);
                                recorder.forceActiveFocus();
                            }
                        }
                    }
                }
                FormCard.FormDelegateSeparator {}
                FormCard.FormSwitchDelegate {
                    id: fixedSwitch
                    text: "Fixed delay"
                    description: "Ignore real timing and insert the same pause between events"
                }
                FormRow {
                    text: "Fixed delay (ms)"
                    enabled: fixedSwitch.checked
                    trailing: QQC2.SpinBox {
                        id: fixedMs
                        from: 1; to: page.app.statics.maxDelay
                        value: 20
                        editable: true
                    }
                }
            }

            SectionHeader {
                title: "Events"
                QQC2.Label {
                    text: (page.mac ? page.mac.events.length : 0) + " / " + page.maxEvents
                    opacity: 0.6
                    font: Kirigami.Theme.smallFont
                }
                QQC2.ToolButton {
                    icon.name: "chronometer"
                    text: "Delay"
                    display: page.wide ? QQC2.AbstractButton.TextBesideIcon : QQC2.AbstractButton.IconOnly
                    onClicked: page.backend.insertMacroDelay(page.current, 50)
                    QQC2.ToolTip.visible: hovered
                    QQC2.ToolTip.text: "Insert a 50 ms delay"
                }
                QQC2.ToolButton {
                    icon.name: "input-mouse"
                    text: "Click"
                    display: page.wide ? QQC2.AbstractButton.TextBesideIcon : QQC2.AbstractButton.IconOnly
                    onClicked: clickMenu.popup()
                    QQC2.ToolTip.visible: hovered
                    QQC2.ToolTip.text: "Insert a mouse click"
                    QQC2.Menu {
                        id: clickMenu
                        Repeater {
                            model: ["Left click", "Right click", "Middle click", "Back", "Forward"]
                            delegate: QQC2.MenuItem {
                                required property string modelData
                                required property int index
                                text: modelData
                                onTriggered: page.backend.insertMacroClick(page.current, index)
                            }
                        }
                    }
                }
            }
            Card {
                FormRow {
                    visible: page.mac && page.mac.events.length === 0
                    text: "No events yet"
                    description: "Press Record and type, or insert delays and clicks"
                    enabled: false
                }
                Repeater {
                    model: page.mac ? page.mac.events.length : 0
                    delegate: FormCard.AbstractFormDelegate {
                        id: ev
                        required property int index
                        readonly property var e: page.mac && page.mac.events[index] ? page.mac.events[index] : ({ label: "", icon: "", delay: -1 })
                        background: null
                        contentItem: RowLayout {
                            spacing: Kirigami.Units.largeSpacing
                            QQC2.Label {
                                text: (ev.index + 1) + "."
                                opacity: 0.5
                                Layout.minimumWidth: Kirigami.Units.gridUnit * 1.5
                                horizontalAlignment: Text.AlignRight
                            }
                            Kirigami.Icon {
                                source: ev.e.icon
                                implicitWidth: Kirigami.Units.iconSizes.smallMedium
                                implicitHeight: implicitWidth
                                color: ev.e.delay >= 0 ? Kirigami.Theme.disabledTextColor : Kirigami.Theme.textColor
                            }
                            QQC2.Label {
                                Layout.fillWidth: true
                                text: ev.e.label
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                            }
                            QQC2.SpinBox {
                                visible: ev.e.delay >= 0
                                from: 1; to: page.app.statics.maxDelay
                                editable: true
                                value: Math.max(1, ev.e.delay)
                                onValueModified: page.backend.setMacroDelay(page.current, ev.index, value)
                                Accessible.name: "Delay in milliseconds"
                            }
                            QQC2.ToolButton {
                                icon.name: "go-up"
                                enabled: ev.index > 0
                                onClicked: page.backend.macroEventOp(page.current, ev.index, 0)
                                Accessible.name: "Move up"
                            }
                            QQC2.ToolButton {
                                icon.name: "go-down"
                                enabled: page.mac && ev.index + 1 < page.mac.events.length
                                onClicked: page.backend.macroEventOp(page.current, ev.index, 1)
                                Accessible.name: "Move down"
                            }
                            QQC2.ToolButton {
                                icon.name: "edit-delete"
                                onClicked: page.backend.macroEventOp(page.current, ev.index, 2)
                                Accessible.name: "Remove event"
                            }
                        }
                    }
                }
            }
        }
    }

    // Receives the keyboard while recording.
    Item {
        id: recorder
        Layout.preferredWidth: 0
        Layout.preferredHeight: 0
        Keys.onShortcutOverride: event => event.accepted = page.recording
        Keys.onPressed: event => {
            if (!page.recording) return;
            event.accepted = page.backend.recordKey(event.nativeScanCode, true, event.isAutoRepeat,
                                                    fixedSwitch.checked ? fixedMs.value : 0);
        }
        Keys.onReleased: event => {
            if (!page.recording) return;
            event.accepted = page.backend.recordKey(event.nativeScanCode, false, event.isAutoRepeat,
                                                    fixedSwitch.checked ? fixedMs.value : 0);
        }
        onActiveFocusChanged: if (!activeFocus && page.recording) page.backend.recordStop()
    }
}
