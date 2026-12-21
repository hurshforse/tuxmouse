// Small coloured pill: feature status ("Hardware verified", "Experimental"),
// "Simulated" badge, etc.
import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

Rectangle {
    id: pill

    /// verified | implemented | experimental | unsupported | simulated | info
    property string kind: "implemented"
    property string text

    readonly property color tone: {
        switch (kind) {
        case "verified": return Kirigami.Theme.positiveTextColor;
        case "experimental":
        case "simulated": return Kirigami.Theme.neutralTextColor;
        case "unsupported": return Kirigami.Theme.negativeTextColor;
        default: return Kirigami.Theme.linkColor;
        }
    }

    implicitWidth: label.implicitWidth + Kirigami.Units.largeSpacing * 1.5
    implicitHeight: label.implicitHeight + Kirigami.Units.smallSpacing
    radius: height / 2
    color: Qt.rgba(tone.r, tone.g, tone.b, 0.14)
    border.width: 1
    border.color: Qt.rgba(tone.r, tone.g, tone.b, 0.45)

    QQC2.Label {
        id: label
        anchors.centerIn: parent
        text: pill.text
        color: pill.tone
        font.family: Kirigami.Theme.smallFont.family
        font.pixelSize: Math.round(Kirigami.Theme.smallFont.pixelSize > 0 ? Kirigami.Theme.smallFont.pixelSize : Kirigami.Theme.defaultFont.pixelSize * 0.85)
        font.weight: Font.DemiBold
    }
}
