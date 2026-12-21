// Header bar: model, connection, battery, simulated badge, busy indicator,
// the live DPI chip (active stage colour) and the main menu button.
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

QQC2.ToolBar {
    id: bar
    property var app
    readonly property var backend: app.backend
    readonly property bool hasDevice: backend.modelName.length > 0
    readonly property bool compact: width < Kirigami.Units.gridUnit * 34
    signal menuRequested(Item button)

    function batteryIcon(p, charging) {
        const level = Math.min(100, Math.round(p / 20) * 20);
        const lv = ("00" + level).slice(-3);
        return charging ? "battery-" + lv + "-charging" : "battery-" + lv;
    }

    contentItem: RowLayout {
        spacing: Kirigami.Units.largeSpacing

        Image {
            source: "qrc:/tuxmouse/icons/io.github.tuxmouse.TuxMouse.svg"
            sourceSize.width: Kirigami.Units.iconSizes.medium
            sourceSize.height: Kirigami.Units.iconSizes.medium
            Layout.leftMargin: Kirigami.Units.smallSpacing
            Accessible.ignored: true
        }
        ColumnLayout {
            spacing: 0
            Layout.fillWidth: true
            Layout.minimumWidth: Kirigami.Units.gridUnit * 4
            Kirigami.Heading {
                Layout.fillWidth: true
                level: 4
                text: bar.hasDevice ? bar.backend.modelName : "TuxMouse"
                elide: Text.ElideRight
            }
            RowLayout {
                spacing: Kirigami.Units.smallSpacing
                visible: bar.hasDevice
                Kirigami.Icon {
                    source: bar.backend.connection === "wired" ? "drive-removable-media-usb" : "network-wireless"
                    implicitWidth: Kirigami.Units.iconSizes.small
                    implicitHeight: implicitWidth
                    opacity: 0.8
                }
                QQC2.Label {
                    text: bar.backend.link === "offline" ? "Asleep"
                          : bar.backend.connection === "wired" ? "Wired" : "Wireless"
                    opacity: 0.7
                    font: Kirigami.Theme.smallFont
                }
                Kirigami.Icon {
                    visible: bar.backend.batteryPercent >= 0
                    source: bar.batteryIcon(bar.backend.batteryPercent, bar.backend.charging)
                    implicitWidth: Kirigami.Units.iconSizes.small
                    implicitHeight: implicitWidth
                    Layout.leftMargin: Kirigami.Units.smallSpacing
                }
                QQC2.Label {
                    visible: bar.backend.batteryPercent >= 0
                    text: bar.backend.batteryPercent + " %" + (bar.backend.charging ? " · charging" : "")
                    opacity: 0.7
                    font: Kirigami.Theme.smallFont
                }
            }
        }

        StatusPill {
            visible: bar.backend.simulated && !bar.compact
            kind: "simulated"
            text: "Simulated"
            QQC2.ToolTip.visible: simHover.hovered
            QQC2.ToolTip.text: "No hardware is being used: this is the built-in simulator"
            HoverHandler { id: simHover }
        }

        QQC2.BusyIndicator {
            visible: bar.backend.busy
            running: visible
            implicitWidth: Kirigami.Units.iconSizes.smallMedium
            implicitHeight: implicitWidth
            QQC2.ToolTip.visible: visible && busyHover.hovered
            QQC2.ToolTip.text: "Talking to the mouse…"
            HoverHandler { id: busyHover }
        }

        // Live DPI: the active stage's value in its indicator colour.
        Rectangle {
            id: dpiChip
            visible: bar.backend.connected && bar.backend.activeStage >= 0
            readonly property color tone: bar.backend.activeStageColor
            implicitHeight: dpiRow.implicitHeight + Kirigami.Units.smallSpacing * 2
            implicitWidth: dpiRow.implicitWidth + Kirigami.Units.largeSpacing * 2
            radius: height / 2
            color: Qt.rgba(tone.r, tone.g, tone.b, 0.16)
            border.width: 1
            border.color: Qt.rgba(tone.r, tone.g, tone.b, 0.7)
            Accessible.name: "Active DPI " + bar.backend.activeDpi + ", stage " + (bar.backend.activeStage + 1)
            QQC2.ToolTip.visible: dpiHover.hovered
            QQC2.ToolTip.text: "Active DPI stage " + (bar.backend.activeStage + 1) + " (follows the DPI buttons on the mouse)"
            HoverHandler { id: dpiHover }
            RowLayout {
                id: dpiRow
                anchors.centerIn: parent
                spacing: Kirigami.Units.smallSpacing
                Rectangle {
                    implicitWidth: Kirigami.Units.smallSpacing * 2
                    implicitHeight: implicitWidth
                    radius: width / 2
                    color: dpiChip.tone
                    border.width: 1
                    border.color: Qt.rgba(0, 0, 0, 0.3)
                }
                QQC2.Label {
                    text: (bar.compact ? "" : "DPI ") + bar.backend.activeDpi
                    font.weight: Font.DemiBold
                    font.features: { "tnum": 1 }
                }
            }
        }

        QQC2.ToolButton {
            id: menuButton
            icon.name: "application-menu"
            onClicked: bar.menuRequested(menuButton)
            QQC2.ToolTip.visible: hovered
            QQC2.ToolTip.text: "Main Menu"
            Accessible.name: "Main Menu"
        }
    }
}
