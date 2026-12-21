// "Unsaved changes" bar with Revert / Apply.
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

Rectangle {
    id: dirty
    property var app
    readonly property var backend: app.backend
    implicitHeight: row.implicitHeight + Kirigami.Units.largeSpacing * 2
    color: Qt.rgba(Kirigami.Theme.highlightColor.r, Kirigami.Theme.highlightColor.g, Kirigami.Theme.highlightColor.b, 0.12)

    Kirigami.Separator {
        anchors { left: parent.left; right: parent.right; top: parent.top }
    }
    RowLayout {
        id: row
        anchors.fill: parent
        anchors.leftMargin: Kirigami.Units.gridUnit
        anchors.rightMargin: Kirigami.Units.largeSpacing
        spacing: Kirigami.Units.largeSpacing
        Kirigami.Icon {
            source: "document-edit"
            implicitWidth: Kirigami.Units.iconSizes.smallMedium
            implicitHeight: implicitWidth
            color: Kirigami.Theme.highlightColor
        }
        QQC2.Label {
            Layout.fillWidth: true
            text: dirty.width > Kirigami.Units.gridUnit * 24 ? "Unsaved changes — not on the mouse yet" : "Unsaved changes"
            font.weight: Font.DemiBold
            elide: Text.ElideRight
        }
        QQC2.Button {
            text: "Revert"
            icon.name: "edit-undo"
            onClicked: dirty.backend.revert()
            QQC2.ToolTip.visible: hovered
            QQC2.ToolTip.text: "Discard the changes"
        }
        QQC2.Button {
            text: "Apply"
            icon.name: "dialog-ok-apply"
            highlighted: true
            enabled: !dirty.backend.busy
            onClicked: dirty.backend.apply()
            QQC2.ToolTip.visible: hovered
            QQC2.ToolTip.text: "Write the changes to the mouse"
        }
    }
}
