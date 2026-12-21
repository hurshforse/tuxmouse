// Device page: identification, model notes, feature status and diagnostics.
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard

PageScroll {
    id: page
    property var app
    readonly property var backend: app.backend
    readonly property var modelInfo: app.modelInfo
    readonly property var stat: app.stat

    SectionHeader { title: "Device" }
    Card {
        FormRow { text: "Model"; description: page.modelInfo ? page.modelInfo.name : "—" }
        FormCard.FormDelegateSeparator {}
        FormRow { text: "Firmware ID"; description: page.stat.firmware || "Unknown" }
        FormCard.FormDelegateSeparator {}
        FormRow { text: "Connection"; description: page.stat.connectionLabel || "Unknown" }
        FormCard.FormDelegateSeparator {}
        FormRow {
            text: "State"
            description: page.stat.link === "connected" ? "Online" : page.stat.link === "offline" ? "Asleep / off" : "Not connected"
        }
        FormCard.FormDelegateSeparator {}
        FormRow {
            text: "Battery"
            description: page.backend.batteryPercent < 0 ? "Unknown"
                         : page.backend.batteryPercent + " %" + (page.backend.charging ? " (charging)" : "")
        }
        FormCard.FormDelegateSeparator {}
        FormRow { text: "Device node"; description: page.stat.devnode || "—" }
        FormCard.FormDelegateSeparator { visible: page.backend.simulated }
        FormRow {
            visible: page.backend.simulated
            text: "Mode"
            description: "Simulator — no hardware is used"
            trailing: StatusPill { kind: "simulated"; text: "Simulated" }
        }
    }

    SectionHeader {
        visible: page.modelInfo && page.modelInfo.notes.length > 0
        title: "Good to Know"
        description: "Behaviour of this model confirmed on real hardware."
    }
    Card {
        visible: page.modelInfo && page.modelInfo.notes.length > 0
        Repeater {
            model: page.modelInfo ? page.modelInfo.notes : []
            delegate: FormRow {
                required property var modelData
                text: modelData.text
                textItem.wrapMode: Text.Wrap
                textItem.textFormat: Text.PlainText
                leading: Kirigami.Icon { source: modelData.icon; implicitWidth: Kirigami.Units.iconSizes.smallMedium; implicitHeight: implicitWidth }
            }
        }
    }

    SectionHeader {
        title: "General"
        description: "How TuxMouse runs on this computer."
    }
    Card {
        FormRow {
            text: "Keep running in the system tray"
            description: tray.enabled
                         ? "Closing the window hides TuxMouse in the system tray, where the icon shows the battery level (without a tray, closing quits)"
                         : "No system tray: closing the window quits TuxMouse"
            descriptionItem.wrapMode: Text.Wrap
            enabled: tray.enabled
            trailing: QQC2.Switch {
                checked: page.backend.closeToTray
                onToggled: page.backend.changeCloseToTray(checked)
                Accessible.name: "Keep running in the system tray"
            }
        }
        FormCard.FormDelegateSeparator {}
        FormRow {
            text: "Start on login"
            description: "Starts TuxMouse when you log in to this desktop"
            descriptionItem.wrapMode: Text.Wrap
            trailing: QQC2.Switch {
                checked: page.backend.autostart
                // A refused write leaves the backend value unchanged (no
                // notify): rebind so the switch shows what is on disk.
                onToggled: {
                    page.backend.changeAutostart(checked);
                    checked = Qt.binding(() => page.backend.autostart);
                }
                Accessible.name: "Start on login"
            }
        }
        FormCard.FormDelegateSeparator {}
        FormRow {
            text: "Start hidden in the tray"
            description: "When started on login, show only the tray icon (the window opens if there is no tray)"
            descriptionItem.wrapMode: Text.Wrap
            enabled: page.backend.autostart
            trailing: QQC2.Switch {
                checked: page.backend.autostartMinimized
                onToggled: {
                    page.backend.changeAutostartMinimized(checked);
                    checked = Qt.binding(() => page.backend.autostartMinimized);
                }
                Accessible.name: "Start hidden in the tray"
            }
        }
    }

    SectionHeader {
        title: "Feature Status"
        description: "How well each feature is understood for this model. Only verified wire formats are written to the mouse."
    }
    Card {
        Repeater {
            model: page.modelInfo ? page.modelInfo.features : []
            delegate: FormRow {
                required property var modelData
                text: modelData.name
                description: modelData.description
                trailing: StatusPill { kind: modelData.status.id; text: modelData.status.label }
            }
        }
    }

    SectionHeader { title: "Diagnostics" }
    Card {
        FormRow {
            text: "Diagnostics report"
            description: "Versions, device state, configuration and recent log — useful for bug reports"
            descriptionItem.wrapMode: Text.Wrap
            trailing: QQC2.Button {
                text: "Copy"
                icon.name: "edit-copy"
                onClicked: page.backend.copyDiagnostics()
            }
        }
        FormCard.FormDelegateSeparator {}
        FormRow {
                        clickable: true
            id: logToggle
            text: "Recent log"
            icon.name: "view-list-text"
            checkable: true
            trailing: Kirigami.Icon {
                source: logToggle.checked ? "arrow-up" : "arrow-down"
                implicitWidth: Kirigami.Units.iconSizes.small
                implicitHeight: implicitWidth
            }
        }
        FormCard.AbstractFormDelegate {
            visible: logToggle.checked
            background: null
            contentItem: QQC2.TextArea {
                readOnly: true
                wrapMode: Text.WrapAnywhere
                text: page.stat.log || ""
                font.family: "monospace"
                font.pixelSize: Math.round(Kirigami.Theme.defaultFont.pixelSize * 0.9)
                background: null
            }
        }
    }
}
