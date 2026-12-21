// Shown while no supported mouse is connected (or the mouse is asleep).
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard

PageScroll {
    id: page
    property var app
    readonly property var backend: app.backend
    readonly property bool offline: backend.link === "offline"
    maximumWidth: Kirigami.Units.gridUnit * 30

    Item { Layout.preferredHeight: Kirigami.Units.gridUnit * 1.5 }

    Image {
        Layout.alignment: Qt.AlignHCenter
        source: "qrc:/tuxmouse/icons/io.github.tuxmouse.TuxMouse.svg"
        sourceSize.width: Kirigami.Units.gridUnit * 7
        sourceSize.height: Kirigami.Units.gridUnit * 7
        opacity: page.offline ? 0.5 : 1
        Accessible.ignored: true
    }
    Kirigami.Heading {
        Layout.fillWidth: true
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        level: 1
        text: page.offline ? "Mouse Is Asleep" : "Connect your Redragon M811"
    }
    QQC2.Label {
        Layout.fillWidth: true
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        opacity: 0.75
        text: page.offline
              ? "The receiver is connected, but the mouse is switched off or sleeping. Move the mouse or switch it on to continue."
              : "Plug in the USB receiver or connect the mouse with its cable. TuxMouse detects it automatically."
    }

    Card {
        visible: !page.offline
        Layout.topMargin: Kirigami.Units.largeSpacing
        FormRow {
            text: "Wireless"
            description: "Insert the 2.4 GHz receiver and switch the mouse on (switch underneath)."
            descriptionItem.wrapMode: Text.Wrap
            leading: Kirigami.Icon { source: "network-wireless"; implicitWidth: Kirigami.Units.iconSizes.smallMedium; implicitHeight: implicitWidth }
        }
        FormCard.FormDelegateSeparator {}
        FormRow {
            text: "Wired"
            description: "Connect the mouse with its USB cable."
            leading: Kirigami.Icon { source: "drive-removable-media-usb"; implicitWidth: Kirigami.Units.iconSizes.smallMedium; implicitHeight: implicitWidth }
        }
    }

    Kirigami.InlineMessage {
        Layout.fillWidth: true
        visible: page.backend.permissionDenied
        type: Kirigami.MessageType.Warning
        text: page.backend.udevHelp
    }
    Rectangle {
        Layout.fillWidth: true
        visible: page.backend.permissionDenied
        implicitHeight: cmd.implicitHeight + Kirigami.Units.largeSpacing * 2
        radius: Kirigami.Units.cornerRadius
        color: Kirigami.Theme.alternateBackgroundColor
        border.width: 1
        border.color: Qt.rgba(Kirigami.Theme.textColor.r, Kirigami.Theme.textColor.g, Kirigami.Theme.textColor.b, 0.15)
        RowLayout {
            id: cmd
            anchors.fill: parent
            anchors.margins: Kirigami.Units.largeSpacing
            QQC2.TextArea {
                Layout.fillWidth: true
                readOnly: true
                wrapMode: Text.WrapAnywhere
                text: page.backend.udevCommand
                font.family: "monospace"
                background: null
                padding: 0
            }
            QQC2.ToolButton {
                icon.name: "edit-copy"
                onClicked: page.backend.copyText(page.backend.udevCommand, "Command copied")
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.text: "Copy command"
                Accessible.name: "Copy command"
            }
        }
    }
    QQC2.Label {
        Layout.fillWidth: true
        visible: page.backend.statusMessage.length > 0 && !page.backend.permissionDenied
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        opacity: 0.7
        font: Kirigami.Theme.smallFont
        text: page.backend.statusMessage
    }

    RowLayout {
        Layout.alignment: Qt.AlignHCenter
        Layout.topMargin: Kirigami.Units.largeSpacing
        spacing: Kirigami.Units.largeSpacing
        QQC2.Button {
            visible: !page.offline
            text: "Try the Simulator"
            icon.name: "system-run"
            highlighted: true
            onClicked: page.backend.startSimulator()
        }
        QQC2.Button {
            text: "Retry"
            icon.name: "view-refresh"
            onClicked: page.backend.retry()
        }
    }
    Item { Layout.preferredHeight: Kirigami.Units.gridUnit }
}
