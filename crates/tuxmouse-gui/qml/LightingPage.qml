// Lighting page: live preview on the illustration, effect cards (only the
// effects this model supports) and the active effect's parameters.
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
    readonly property var modelInfo: app.modelInfo
    readonly property var effects: modelInfo ? modelInfo.effects : []
    readonly property var caps: cfg ? effects.find(e => e.id === cfg.effect) : null
    readonly property var params: cfg ? cfg.params : null

    function effectIcon(id) {
        switch (id) {
        case "Off": return "redshift-status-off";
        case "Steady":
        case "ColorfulSteady": return "color-management";
        case "Breathing": return "weather-clear-night";
        case "Neon": return "color-picker";
        case "Flicker": return "flashlight-on";
        default: return "view-visible";
        }
    }

    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: Kirigami.Units.gridUnit * (page.columnWidth >= Kirigami.Units.gridUnit * 40 ? 16 : 22)
        radius: Kirigami.Units.cornerRadius * 2
        color: Kirigami.Theme.alternateBackgroundColor
        border.width: 1
        border.color: Qt.rgba(Kirigami.Theme.textColor.r, Kirigami.Theme.textColor.g, Kirigami.Theme.textColor.b, 0.1)
        MouseIllustration {
            anchors.fill: parent
            anchors.margins: Kirigami.Units.largeSpacing
            backend: page.backend
            geom: page.app.statics.illustration
            cfg: page.cfg
            modelInfo: page.modelInfo
            interactive: false
            animate: true
            windowShown: page.app.windowShown
        }
    }

    SectionHeader {
        title: "Effect"
        description: "Preview is approximate; the mouse shows the effect after Apply."
        StatusPill {
            visible: page.modelInfo && page.modelInfo.lightingStatus.id !== "verified"
            kind: page.modelInfo ? page.modelInfo.lightingStatus.id : ""
            text: page.modelInfo ? page.modelInfo.lightingStatus.label : ""
        }
    }

    GridLayout {
        id: grid
        Layout.fillWidth: true
        readonly property real cardMin: Kirigami.Units.gridUnit * 8
        columns: Math.max(2, Math.min(page.effects.length, Math.floor((width + columnSpacing) / (cardMin + columnSpacing))))
        columnSpacing: Kirigami.Units.largeSpacing
        rowSpacing: Kirigami.Units.largeSpacing

        Repeater {
            model: page.effects
            delegate: QQC2.AbstractButton {
                id: card
                required property var modelData
                required property int index
                readonly property bool current: page.cfg && page.cfg.effect === modelData.id
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: grid.cardMin
                hoverEnabled: true
                checkable: true
                checked: current
                onClicked: {
                    page.backend.setEffect(modelData.id);
                    checked = Qt.binding(() => card.current);
                }
                Accessible.name: modelData.label + ", " + modelData.status.label
                QQC2.ToolTip.visible: hovered
                QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
                QQC2.ToolTip.text: modelData.label + " — " + modelData.status.label

                padding: Kirigami.Units.largeSpacing
                background: Rectangle {
                    radius: Kirigami.Units.cornerRadius * 2
                    color: card.current ? Qt.rgba(Kirigami.Theme.highlightColor.r, Kirigami.Theme.highlightColor.g, Kirigami.Theme.highlightColor.b, 0.15)
                         : card.hovered ? Qt.rgba(Kirigami.Theme.textColor.r, Kirigami.Theme.textColor.g, Kirigami.Theme.textColor.b, 0.05)
                         : Kirigami.Theme.backgroundColor
                    border.width: card.current ? 2 : 1
                    border.color: card.current ? Kirigami.Theme.highlightColor
                                 : Qt.rgba(Kirigami.Theme.textColor.r, Kirigami.Theme.textColor.g, Kirigami.Theme.textColor.b, 0.15)
                    Rectangle {
                        anchors.fill: parent
                        radius: parent.radius
                        color: "transparent"
                        border.width: 2
                        border.color: Kirigami.Theme.focusColor
                        visible: card.visualFocus
                    }
                }
                contentItem: ColumnLayout {
                    spacing: Kirigami.Units.smallSpacing
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: Kirigami.Units.gridUnit * 2
                        radius: Kirigami.Units.cornerRadius
                        gradient: Gradient {
                            orientation: Gradient.Horizontal
                            GradientStop { position: 0.0; color: page.cfg ? page.cfg.swatches[card.index][0] : "black" }
                            GradientStop { position: 0.25; color: page.cfg ? page.cfg.swatches[card.index][2] : "black" }
                            GradientStop { position: 0.5; color: page.cfg ? page.cfg.swatches[card.index][4] : "black" }
                            GradientStop { position: 0.75; color: page.cfg ? page.cfg.swatches[card.index][6] : "black" }
                            GradientStop { position: 1.0; color: page.cfg ? page.cfg.swatches[card.index][8] : "black" }
                        }
                    }
                    RowLayout {
                        Layout.alignment: Qt.AlignHCenter
                        spacing: Kirigami.Units.smallSpacing
                        Kirigami.Icon {
                            source: page.effectIcon(card.modelData.id)
                            implicitWidth: Kirigami.Units.iconSizes.small
                            implicitHeight: implicitWidth
                        }
                        QQC2.Label {
                            text: card.modelData.label
                            font.weight: card.current ? Font.DemiBold : Font.Normal
                            elide: Text.ElideRight
                        }
                    }
                    StatusPill {
                        Layout.alignment: Qt.AlignHCenter
                        visible: card.modelData.status.id !== "verified"
                        kind: card.modelData.status.id
                        text: card.modelData.status.label
                    }
                    Item {
                        // Keeps cards of one row equally tall.
                        Layout.fillHeight: true
                        visible: card.modelData.status.id === "verified"
                        implicitHeight: Kirigami.Units.gridUnit
                    }
                }
            }
        }
    }

    SectionHeader {
        title: page.cfg ? page.cfg.effectLabel + " Settings" : "Settings"
        StatusPill {
            visible: page.cfg && page.cfg.effectStatus && page.cfg.effectStatus.id !== "verified"
            kind: page.cfg && page.cfg.effectStatus ? page.cfg.effectStatus.id : ""
            text: page.cfg && page.cfg.effectStatus ? page.cfg.effectStatus.label : ""
        }
    }
    Card {
        FormRow {
            visible: page.cfg && !page.cfg.effectSupported
            text: page.cfg ? page.cfg.effectLabel + " is not supported by this mouse's firmware" : ""
            description: "The mouse reports this effect, but it lights nothing. Pick another effect above."
            descriptionItem.wrapMode: Text.Wrap
        }
        FormRow {
            visible: page.caps && page.caps.status.id === "experimental" && !page.backend.experimental
            text: "Experimental effect"
            description: "Not fully verified on hardware. Enable experimental features in the main menu to write it to the mouse."
            descriptionItem.wrapMode: Text.Wrap
            leading: Kirigami.Icon { source: "dialog-warning"; implicitWidth: Kirigami.Units.iconSizes.smallMedium; implicitHeight: implicitWidth }
        }
        FormRow {
            visible: !!page.caps && page.caps.speed
            text: "Speed"
            trailing: LevelSlider {
                maximum: page.modelInfo ? page.modelInfo.maxSpeed : 4
                level: page.params ? page.params.speed : 0
                onPicked: v => page.backend.setEffectParam("speed", v)
                Accessible.name: "Speed"
            }
        }
        FormRow {
            visible: !!page.caps && page.caps.brightness
            text: "Brightness"
            trailing: LevelSlider {
                maximum: page.modelInfo ? page.modelInfo.maxBrightness : 4
                level: page.params ? page.params.brightness : 0
                onPicked: v => page.backend.setEffectParam("brightness", v)
                Accessible.name: "Brightness"
            }
        }
        FormCard.FormSwitchDelegate {
            visible: !!page.caps && page.caps.direction
            text: "Reverse direction"
            checked: page.params ? page.params.reverse : false
            onToggled: page.backend.setEffectParam("reverse", checked ? 1 : 0)
        }
        // Quick picks plus any colour from the dialog (Steady). Title above a
        // wrapping row, so it fits a narrow window.
        FormCard.AbstractFormDelegate {
            visible: !!page.caps && page.caps.colors > 0 && page.caps.presets.length > 0
            hoverEnabled: false
            focusPolicy: Qt.NoFocus
            contentItem: ColumnLayout {
                id: picks
                readonly property string currentColor: page.params && page.params.colors.length > 0 ? page.params.colors[0] : ""
                readonly property bool custom: !!page.caps && currentColor !== ""
                                               && !page.caps.presets.some(p => p.color === currentColor)
                function pickCustom() {
                    page.app.pickColor(currentColor, "Custom colour", c => page.backend.setEffectColor(0, c));
                }
                spacing: Kirigami.Units.smallSpacing
                QQC2.Label {
                    text: "Colour"
                }
                Flow {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    spacing: Kirigami.Units.smallSpacing
                    Repeater {
                        model: page.caps ? page.caps.presets : []
                        delegate: Item {
                            required property var modelData
                            implicitWidth: preset.implicitWidth
                            implicitHeight: customButton.implicitHeight
                            ColorSwatchButton {
                                id: preset
                                anchors.centerIn: parent
                                swatch: parent.modelData.color
                                title: parent.modelData.name
                                selected: picks.currentColor === parent.modelData.color
                                Accessible.checkable: true
                                Accessible.checked: selected
                                onClicked: page.backend.setEffectColor(0, parent.modelData.color)
                            }
                        }
                    }
                    Item {
                        visible: picks.custom
                        implicitWidth: customSwatch.implicitWidth
                        implicitHeight: customButton.implicitHeight
                        ColorSwatchButton {
                            id: customSwatch
                            anchors.centerIn: parent
                            swatch: picks.currentColor || "white"
                            title: "Custom colour " + picks.currentColor
                            selected: true
                            Accessible.checkable: true
                            Accessible.checked: true
                            onClicked: picks.pickCustom()
                        }
                    }
                    QQC2.Button {
                        id: customButton
                        text: "Custom…"
                        icon.name: "color-picker"
                        Accessible.name: "Custom colour"
                        onClicked: picks.pickCustom()
                    }
                }
            }
        }
        // Effects without quick picks: one swatch per colour.
        FormCard.AbstractFormDelegate {
            id: colourList
            readonly property int count: page.params ? page.params.colors.length : 0
            readonly property bool variable: !!page.caps && page.caps.variableColors
            visible: !!page.caps && page.caps.colors > 0 && page.caps.presets.length === 0
            hoverEnabled: false
            focusPolicy: Qt.NoFocus
            contentItem: ColumnLayout {
                spacing: Kirigami.Units.smallSpacing
                QQC2.Label {
                    text: page.caps && page.caps.colors === 1 ? "Colour" : "Colours"
                }
                QQC2.Label {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    visible: !!page.caps && page.caps.colors > 1
                    text: "The effect cycles through these colours"
                    color: Kirigami.Theme.disabledTextColor
                    wrapMode: Text.Wrap
                    font: Kirigami.Theme.smallFont
                }
                Flow {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    spacing: Kirigami.Units.largeSpacing
                    Repeater {
                        id: colourRows
                        // A count, not the list: delegates (and keyboard focus) survive edits.
                        model: colourList.count
                        delegate: Row {
                            id: entry
                            readonly property Item remove: removeButton
                            required property int index
                            readonly property string value: (page.params && page.params.colors[index]) || "white"
                            spacing: 2
                            ColorSwatchButton {
                                anchors.verticalCenter: parent.verticalCenter
                                swatch: entry.value
                                title: "Colour " + (entry.index + 1)
                                onClicked: {
                                    const i = entry.index;
                                    page.app.pickColor(entry.value, "Colour " + (i + 1),
                                                       c => page.backend.setEffectColor(i, c));
                                }
                            }
                            QQC2.ToolButton {
                                id: removeButton
                                visible: colourList.variable
                                enabled: colourList.count > 1
                                icon.name: "list-remove"
                                display: QQC2.AbstractButton.IconOnly
                                text: "Remove colour " + (entry.index + 1)
                                Accessible.name: text
                                QQC2.ToolTip.visible: hovered
                                QQC2.ToolTip.text: text
                                QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
                                onClicked: {
                                    // This row may go away; keep keyboard focus on the page.
                                    const keyboard = removeButton.visualFocus;
                                    const next = addButton;
                                    page.backend.removeEffectColor(entry.index);
                                    if (keyboard)
                                        next.forceActiveFocus(Qt.TabFocusReason);
                                }
                            }
                        }
                    }
                    QQC2.Button {
                        id: addButton
                        visible: colourList.variable
                        enabled: !!page.caps && colourList.count < page.caps.colors
                        text: "Add colour"
                        icon.name: "list-add"
                        Accessible.name: text
                        onClicked: {
                            // Disabled once the list is full; keep keyboard focus nearby.
                            const keyboard = addButton.visualFocus;
                            page.backend.addEffectColor();
                            if (keyboard && !addButton.enabled)
                                colourRows.itemAt(colourList.count - 1)?.remove.forceActiveFocus(Qt.TabFocusReason);
                        }
                    }
                }
            }
        }
        FormRow {
            visible: !!page.caps && !page.caps.speed && !page.caps.brightness && !page.caps.direction && page.caps.colors === 0
            text: page.cfg && page.cfg.effect === "Off" ? "All LEDs are switched off" : "This effect has no adjustable settings"
        }
    }
    QQC2.Label {
        Layout.fillWidth: true
        text: "Lights stay off while the switch under the mouse is set to Eco."
        color: Kirigami.Theme.disabledTextColor
        wrapMode: Text.Wrap
        font: Kirigami.Theme.smallFont
    }
}
