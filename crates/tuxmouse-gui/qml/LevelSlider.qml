// Discrete 0..maximum slider with tick labels; emits `picked` on release.
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

RowLayout {
    id: ls
    property int maximum: 4
    property int level: 0
    signal picked(int value)
    spacing: Kirigami.Units.smallSpacing

    QQC2.Slider {
        id: slider
        Layout.preferredWidth: Kirigami.Units.gridUnit * 10
        from: 0
        to: ls.maximum
        stepSize: 1
        snapMode: QQC2.Slider.SnapAlways
        onMoved: if (Math.round(value) !== ls.level) ls.picked(Math.round(value))
        Binding on value {
            when: !slider.pressed
            value: ls.level
            restoreMode: Binding.RestoreNone
        }
    }
    QQC2.Label {
        text: (Math.round(slider.value) + 1) + " / " + (ls.maximum + 1)
        opacity: 0.7
        font.features: { "tnum": 1 }
        Layout.minimumWidth: Kirigami.Units.gridUnit * 2
    }
}
