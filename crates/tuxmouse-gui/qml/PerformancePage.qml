// Performance page: DPI stages (value, colour, active stage) and polling rate.
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard

PageScroll {
    id: page
    property var app
    readonly property var backend: app.backend
    readonly property var cfg: app.cfg
    readonly property var lim: app.modelInfo ? app.modelInfo.dpi : ({ min: 50, max: 26000, step: 50, maxStages: 8 })
    readonly property int stageCount: cfg ? cfg.dpi.stages.length : 0
    readonly property bool xy: cfg ? cfg.dpi.xy : false

    // Logarithmic slider: equal travel for 400 -> 800 and 8000 -> 16000.
    function toPos(v) { return Math.log(v / lim.min) / Math.log(lim.max / lim.min); }
    function fromPos(p) {
        const v = lim.min * Math.pow(lim.max / lim.min, p);
        return Math.round(v / lim.step) * lim.step;
    }

    SectionHeader {
        title: "DPI Stages"
        description: "The DPI buttons cycle through these stages. " + page.lim.min + " – " + page.lim.max
                     + " DPI in steps of " + page.lim.step + "; up to " + page.lim.maxStages + " stages."
        QQC2.Button {
            text: "Add Stage"
            icon.name: "list-add"
            enabled: page.stageCount < page.lim.maxStages
            onClicked: page.backend.addStage()
        }
    }

    Card {
        QQC2.ButtonGroup { id: activeGroup }
        Repeater {
            // Driven by the count, so delegates (and a dragged slider) survive edits.
            model: page.stageCount
            delegate: FormCard.AbstractFormDelegate {
                id: row
                required property int index
                readonly property var stage: page.cfg && page.cfg.dpi.stages[index] ? page.cfg.dpi.stages[index] : ({ x: 800, y: 800, color: "#ffffff" })
                readonly property bool isActive: page.cfg && page.cfg.dpi.current === index
                background: Rectangle {
                    color: row.isActive ? Qt.rgba(Kirigami.Theme.highlightColor.r, Kirigami.Theme.highlightColor.g, Kirigami.Theme.highlightColor.b, 0.08) : "transparent"
                }
                contentItem: ColumnLayout {
                    spacing: Kirigami.Units.smallSpacing
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Kirigami.Units.largeSpacing
                        QQC2.RadioButton {
                            QQC2.ButtonGroup.group: activeGroup
                            checked: row.isActive
                            onToggled: if (checked) page.backend.setCurrentStage(row.index)
                            QQC2.ToolTip.visible: hovered
                            QQC2.ToolTip.text: "Make this the active stage"
                            Accessible.name: "Active stage " + (row.index + 1)
                        }
                        Rectangle {
                            implicitWidth: Kirigami.Units.smallSpacing * 1.5
                            implicitHeight: Kirigami.Units.gridUnit * 1.6
                            radius: width / 2
                            color: row.stage.color
                        }
                        ColumnLayout {
                            spacing: 0
                            QQC2.Label {
                                text: "Stage " + (row.index + 1)
                                font.weight: row.isActive ? Font.DemiBold : Font.Normal
                            }
                            QQC2.Label {
                                visible: row.isActive
                                text: "Active now"
                                color: Kirigami.Theme.highlightColor
                                font: Kirigami.Theme.smallFont
                            }
                        }
                        Item { Layout.fillWidth: true }
                        QQC2.Label { visible: page.xy; text: "X"; opacity: 0.6 }
                        QQC2.SpinBox {
                            from: page.lim.min; to: page.lim.max; stepSize: page.lim.step
                            editable: true
                            value: row.stage.x
                            onValueModified: page.backend.setStageDpi(row.index, 0, value)
                            Accessible.name: page.xy ? "X DPI" : "DPI"
                            QQC2.ToolTip.visible: hovered
                            QQC2.ToolTip.text: page.xy ? "Horizontal DPI" : "DPI"
                        }
                        QQC2.Label { visible: page.xy; text: "Y"; opacity: 0.6 }
                        QQC2.SpinBox {
                            visible: page.xy
                            from: page.lim.min; to: page.lim.max; stepSize: page.lim.step
                            editable: true
                            value: row.stage.y
                            onValueModified: page.backend.setStageDpi(row.index, 1, value)
                            Accessible.name: "Y DPI"
                        }
                        ColorSwatchButton {
                            swatch: row.stage.color
                            title: "Stage colour"
                            onClicked: page.app.pickColor(row.stage.color, "Stage " + (row.index + 1) + " colour",
                                                          c => page.backend.setStageColor(row.index, c))
                        }
                        QQC2.ToolButton {
                            icon.name: "edit-delete"
                            enabled: page.stageCount > 1
                            onClicked: page.backend.removeStage(row.index)
                            QQC2.ToolTip.visible: hovered
                            QQC2.ToolTip.text: "Remove stage"
                            Accessible.name: "Remove stage " + (row.index + 1)
                        }
                    }
                    QQC2.Slider {
                        id: slider
                        Layout.fillWidth: true
                        from: 0; to: 1
                        onMoved: page.backend.setStageDpi(row.index, 0, page.fromPos(value))
                        Accessible.name: "DPI of stage " + (row.index + 1)
                        Binding on value {
                            when: !slider.pressed
                            value: page.toPos(row.stage.x)
                            restoreMode: Binding.RestoreNone
                        }
                    }
                }
            }
        }
    }

    Card {
        FormCard.FormSwitchDelegate {
            text: "Independent X/Y DPI"
            description: "Use a separate vertical sensitivity for each stage"
            checked: page.xy
            onToggled: page.backend.setXyIndependent(checked)
        }
    }

    SectionHeader {
        title: "Polling Rate"
        description: "How often the mouse reports its position. Higher rates feel smoother but drain the battery faster."
    }
    Card {
        FormCard.AbstractFormDelegate {
            background: null
            contentItem: RowLayout {
                spacing: 0
                Repeater {
                    model: [125, 250, 500, 1000]
                    delegate: QQC2.Button {
                        required property int modelData
                        Layout.fillWidth: true
                        text: modelData + " Hz"
                        checkable: true
                        checked: page.cfg && page.cfg.pollingRate === modelData
                        enabled: page.app.modelInfo && page.app.modelInfo.pollingRates.indexOf(modelData) >= 0
                        highlighted: checked
                        onClicked: {
                            page.backend.setPollingRate(modelData);
                            checked = Qt.binding(() => page.cfg && page.cfg.pollingRate === modelData);
                        }
                        Accessible.name: "Polling rate " + modelData + " Hz"
                    }
                }
            }
        }
    }
}
