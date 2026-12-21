// Round colour button; opens the shared colour dialog.
import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

QQC2.AbstractButton {
    id: btn
    property color swatch: "white"
    property string title: "Colour"
    property bool selected: false
    signal picked(color c)

    implicitWidth: Kirigami.Units.iconSizes.medium
    implicitHeight: implicitWidth
    hoverEnabled: true
    QQC2.ToolTip.visible: hovered && title.length > 0
    QQC2.ToolTip.text: title
    QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
    Accessible.name: title

    contentItem: Item {}
    background: Rectangle {
        radius: width / 2
        color: btn.swatch
        border.width: btn.selected ? 3 : 1
        border.color: btn.selected ? Kirigami.Theme.highlightColor
                     : Qt.rgba(Kirigami.Theme.textColor.r, Kirigami.Theme.textColor.g, Kirigami.Theme.textColor.b, btn.hovered ? 0.6 : 0.3)
        Rectangle {
            anchors.fill: parent
            anchors.margins: 3
            radius: width / 2
            visible: btn.selected
            color: "transparent"
            border.width: 1
            border.color: Kirigami.Theme.backgroundColor
        }
        Rectangle {
            anchors.fill: parent
            radius: width / 2
            color: "transparent"
            border.width: 2
            border.color: Kirigami.Theme.focusColor
            visible: btn.visualFocus
        }
    }
}
