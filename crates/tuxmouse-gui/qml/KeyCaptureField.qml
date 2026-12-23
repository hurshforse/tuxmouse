// Records a key combination. While active it holds the keyboard focus and
// forwards raw key events (nativeScanCode = evdev + 8, autorepeat flag) to
// the backend, which maps them to HID usages; Esc cancels while nothing is
// held. mode 0 = shortcut (modifiers + 2 keys), 1 = single key.
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

FocusScope {
    id: field
    property var backend
    property int slot: 0
    property int mode: 0
    property var chips: []
    readonly property bool active: !!backend && backend.capturing && catcher.activeFocus
    // A recording belongs to the button it was started on.
    onSlotChanged: if (active) backend.captureCancel()

    implicitWidth: row.implicitWidth
    implicitHeight: row.implicitHeight

    RowLayout {
        id: row
        anchors.fill: parent
        spacing: Kirigami.Units.largeSpacing

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: Math.max(chipsView.implicitHeight, hint.implicitHeight) + Kirigami.Units.largeSpacing
            implicitWidth: chipsView.implicitWidth + Kirigami.Units.largeSpacing * 2
            radius: Kirigami.Units.cornerRadius
            color: field.active ? Qt.rgba(Kirigami.Theme.highlightColor.r, Kirigami.Theme.highlightColor.g, Kirigami.Theme.highlightColor.b, 0.12) : "transparent"
            border.width: field.active ? 2 : 0
            border.color: Kirigami.Theme.highlightColor

            KeyChips {
                id: chipsView
                anchors.verticalCenter: parent.verticalCenter
                x: Kirigami.Units.largeSpacing
                visible: !field.active || keys.length > 0
                keys: field.active ? JSON.parse(field.backend.captureChips) : field.chips
            }
            QQC2.Label {
                id: hint
                anchors.verticalCenter: parent.verticalCenter
                x: Kirigami.Units.largeSpacing
                visible: field.active && chipsView.keys.length === 0
                text: field.mode === 0 ? "Press the combination now… (Esc cancels)" : "Press a key now… (Esc cancels)"
                color: Kirigami.Theme.highlightColor
            }
        }

        QQC2.Button {
            id: recordButton
            icon.name: field.active ? "media-playback-stop" : "media-record"
            text: field.active ? "Cancel" : "Record"
            focusPolicy: Qt.NoFocus
            onClicked: {
                if (field.active) {
                    field.backend.captureCancel();
                } else {
                    catcher.forceActiveFocus();
                    field.backend.captureStart(field.slot, field.mode);
                }
            }
        }
    }

    Item {
        id: catcher
        focus: true
        Keys.onShortcutOverride: event => event.accepted = field.active
        Keys.onPressed: event => {
            if (!field.active)
                return;
            field.backend.capturePress(event.nativeScanCode, event.isAutoRepeat);
            event.accepted = true;
        }
        Keys.onReleased: event => {
            if (!field.active)
                return;
            field.backend.captureRelease(event.nativeScanCode, event.isAutoRepeat);
            event.accepted = true;
        }
        onActiveFocusChanged: if (!activeFocus && field.backend && field.backend.capturing) field.backend.captureCancel()
    }
}
