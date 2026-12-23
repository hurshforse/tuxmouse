// A card row: optional leading item, title + description, trailing item.
// Same API as FormCard.FormTextDelegate, but the leading/trailing items are
// parented here (newer Kirigami Addons only proxy them into the layout).
// `clickable` turns it into a list row with hover/press feedback.
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard

FormCard.AbstractFormDelegate {
    id: row

    property string description
    property Item leading: null
    property Item trailing: null
    property bool clickable: false
    property alias textItem: titleLabel
    property alias descriptionItem: descriptionLabel

    hoverEnabled: clickable
    focusPolicy: clickable ? Qt.StrongFocus : Qt.NoFocus
    Accessible.role: clickable ? Accessible.Button : Accessible.StaticText
    Accessible.description: description


    contentItem: RowLayout {
        spacing: Kirigami.Units.largeSpacing

        Kirigami.Icon {
            visible: row.icon.name !== ""
            source: row.icon.name
            implicitWidth: Kirigami.Units.iconSizes.smallMedium
            implicitHeight: implicitWidth
        }
        Item {
            id: leadingBox
            children: row.leading ? [row.leading] : []
            visible: row.leading !== null
            implicitWidth: row.leading ? row.leading.implicitWidth : 0
            implicitHeight: row.leading ? row.leading.implicitHeight : 0
            Layout.preferredWidth: implicitWidth
            Layout.preferredHeight: implicitHeight
            Layout.alignment: Qt.AlignVCenter
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            QQC2.Label {
                id: titleLabel
                Layout.fillWidth: true
                text: row.text
                textFormat: Text.PlainText // may show names from profile files
                elide: Text.ElideRight
                wrapMode: Text.Wrap
                maximumLineCount: 4
                color: row.enabled ? Kirigami.Theme.textColor : Kirigami.Theme.disabledTextColor
                Accessible.ignored: true
            }
            QQC2.Label {
                id: descriptionLabel
                Layout.fillWidth: true
                visible: row.description.length > 0
                text: row.description
                textFormat: Text.PlainText
                color: Kirigami.Theme.disabledTextColor
                wrapMode: Text.Wrap
                elide: Text.ElideRight
                font: Kirigami.Theme.smallFont
                Accessible.ignored: true
            }
        }
        Item {
            id: trailingBox
            children: row.trailing ? [row.trailing] : []
            visible: row.trailing !== null
            implicitWidth: row.trailing ? row.trailing.implicitWidth : 0
            implicitHeight: row.trailing ? row.trailing.implicitHeight : 0
            Layout.preferredWidth: implicitWidth
            Layout.preferredHeight: implicitHeight
            Layout.alignment: Qt.AlignVCenter
        }
    }
}
