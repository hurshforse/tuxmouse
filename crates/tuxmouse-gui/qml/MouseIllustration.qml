// Both views of the mouse side by side (wide) or stacked (tall), with a
// caption under each. Drives the lighting preview: a still frame unless
// `animate` is set, the page is visible and the effect animates (no timer
// runs otherwise, so an idle window costs no CPU).
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

Item {
    id: ill
    property var backend
    property var geom
    property var cfg
    property var modelInfo
    property int selected: -1
    property bool interactive: true
    property bool animate: false
    property bool windowShown: true
    signal picked(int slot)

    property var leds: ({})
    property real t: 0

    // Whichever arrangement draws the views larger.
    readonly property bool sideBySide: Math.min(width / 200, height / 140) >= Math.min(width / 100, height / 280)
    readonly property bool running: animate && visible && windowShown && !!cfg && cfg.effectAnimated

    function refreshLeds() {
        if (!backend || !cfg)
            return;
        leds = JSON.parse(backend.ledFrame(running ? t : cfg.stillTime));
    }
    onCfgChanged: refreshLeds()
    onRunningChanged: refreshLeds()
    Component.onCompleted: refreshLeds()

    Timer {
        interval: 33
        repeat: true
        running: ill.running
        onTriggered: {
            ill.t += interval / 1000;
            ill.refreshLeds();
        }
    }

    function describe(slot) {
        return cfg && cfg.buttons[slot] ? cfg.buttons[slot].description : "";
    }
    function buttonName(slot) {
        return modelInfo && modelInfo.buttons[slot] ? modelInfo.buttons[slot].name : "";
    }

    GridLayout {
        anchors.fill: parent
        columns: ill.sideBySide ? 2 : 1
        rowSpacing: Kirigami.Units.smallSpacing
        columnSpacing: Kirigami.Units.largeSpacing

        Repeater {
            model: [{ which: "top", caption: "Top" }, { which: "side", caption: "Left side" }]
            delegate: ColumnLayout {
                required property var modelData
                // Equal shares for both views (their content differs in width).
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: 100
                Layout.preferredHeight: 100
                spacing: 0
                MouseView {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    which: modelData.which
                    geom: ill.geom
                    leds: ill.leds
                    ringColor: ill.cfg ? ill.cfg.stageColor : "black"
                    selected: ill.selected
                    interactive: ill.interactive
                    describe: ill.describe
                    buttonName: ill.buttonName
                    onPicked: slot => ill.picked(slot)
                }
                QQC2.Label {
                    Layout.alignment: Qt.AlignHCenter
                    text: modelData.caption
                    opacity: 0.6
                    font: Kirigami.Theme.smallFont
                }
            }
        }
    }
}
