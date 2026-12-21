// A key combination as chips: [Ctrl] + [Shift] + [A].
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

RowLayout {
    id: chips
    property var keys: []
    property string placeholder: "None"
    spacing: Kirigami.Units.smallSpacing

    QQC2.Label {
        visible: chips.keys.length === 0
        text: chips.placeholder
        opacity: 0.6
    }
    Repeater {
        model: chips.keys
        delegate: RowLayout {
            required property string modelData
            required property int index
            spacing: Kirigami.Units.smallSpacing
            QQC2.Label {
                visible: index > 0
                text: "+"
                opacity: 0.6
            }
            Rectangle {
                implicitWidth: Math.max(keyLabel.implicitWidth + Kirigami.Units.largeSpacing, implicitHeight)
                implicitHeight: keyLabel.implicitHeight + Kirigami.Units.smallSpacing * 2
                radius: Kirigami.Units.cornerRadius
                color: Kirigami.Theme.alternateBackgroundColor
                border.width: 1
                border.color: Qt.rgba(Kirigami.Theme.textColor.r, Kirigami.Theme.textColor.g, Kirigami.Theme.textColor.b, 0.25)
                Rectangle {
                    anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 1 }
                    height: 2
                    radius: 1
                    color: Qt.rgba(Kirigami.Theme.textColor.r, Kirigami.Theme.textColor.g, Kirigami.Theme.textColor.b, 0.12)
                }
                QQC2.Label {
                    id: keyLabel
                    anchors.centerIn: parent
                    text: modelData
                    font.weight: Font.DemiBold
                    font.family: "monospace"
                }
            }
        }
    }
}
