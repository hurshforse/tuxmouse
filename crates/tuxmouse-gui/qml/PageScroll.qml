// Scrollable page body: a centred column with a maximum width.
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

QQC2.ScrollView {
    id: scroll
    property real maximumWidth: Kirigami.Units.gridUnit * 60
    property real margin: width < Kirigami.Units.gridUnit * 30 ? Kirigami.Units.largeSpacing : Kirigami.Units.gridUnit
    default property alias content: column.data
    readonly property real columnWidth: column.width

    contentWidth: availableWidth
    QQC2.ScrollBar.horizontal.policy: QQC2.ScrollBar.AlwaysOff
    clip: true

    Item {
        width: scroll.availableWidth
        implicitHeight: column.implicitHeight + scroll.margin * 2

        ColumnLayout {
            id: column
            width: Math.min(parent.width - scroll.margin * 2, scroll.maximumWidth)
            x: Math.round((parent.width - width) / 2)
            y: scroll.margin
            spacing: Kirigami.Units.largeSpacing
        }
    }
}
