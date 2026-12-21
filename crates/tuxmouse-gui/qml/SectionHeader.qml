// Section title above a Card, with an optional trailing item (pill/button).
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

RowLayout {
    id: header
    property string title
    property string description
    default property alias trailing: trailingRow.data

    Layout.fillWidth: true
    Layout.topMargin: Kirigami.Units.largeSpacing
    spacing: Kirigami.Units.smallSpacing

    ColumnLayout {
        Layout.fillWidth: true
        spacing: 2
        Kirigami.Heading {
            Layout.fillWidth: true
            level: 4
            text: header.title
            elide: Text.ElideRight
        }
        QQC2.Label {
            Layout.fillWidth: true
            visible: header.description.length > 0
            text: header.description
            wrapMode: Text.Wrap
            opacity: 0.75
            font: Kirigami.Theme.smallFont
        }
    }
    RowLayout {
        id: trailingRow
        Layout.alignment: Qt.AlignRight | Qt.AlignBottom
        spacing: Kirigami.Units.smallSpacing
    }
}
