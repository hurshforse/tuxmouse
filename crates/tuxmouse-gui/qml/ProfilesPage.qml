// Profiles page: host-side profile library, default profile and the
// (saved-only) per-application rules.
import QtCore
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import QtQuick.Dialogs as Dialogs
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard

PageScroll {
    id: page
    property var app
    readonly property var backend: app.backend
    readonly property var prof: app.prof
    readonly property var profiles: prof ? prof.profiles : []
    readonly property var names: profiles.map(p => p.name)
    property string exportName: ""

    Dialogs.FileDialog {
        id: importDialog
        title: "Import Profile"
        fileMode: Dialogs.FileDialog.OpenFile
        nameFilters: ["TuxMouse profile (*.json)", "All files (*)"]
        onAccepted: page.backend.importProfile(selectedFile.toString())
    }
    Dialogs.FileDialog {
        id: exportDialog
        title: "Export Profile"
        fileMode: Dialogs.FileDialog.SaveFile
        defaultSuffix: "json"
        nameFilters: ["TuxMouse profile (*.json)"]
        onAccepted: page.backend.exportProfile(page.exportName, selectedFile.toString())
    }

    SectionHeader {
        title: "Profile Library"
        description: "Profiles are stored on this computer. Loading one changes the settings shown here; press Apply to write them to the mouse."
        QQC2.Button {
            text: "Save Current…"
            icon.name: "document-save"
            onClicked: page.app.askName("Save Current Settings as Profile", page.backend.suggestProfileName(), "Save",
                                        n => page.backend.saveProfile(n))
        }
        QQC2.Button {
            text: "Import…"
            icon.name: "document-import"
            display: page.columnWidth > Kirigami.Units.gridUnit * 30 ? QQC2.AbstractButton.TextBesideIcon : QQC2.AbstractButton.IconOnly
            onClicked: importDialog.open()
            QQC2.ToolTip.visible: hovered && display === QQC2.AbstractButton.IconOnly
            QQC2.ToolTip.text: "Import profile…"
        }
    }
    Card {
        FormRow {
            visible: page.profiles.length === 0
            text: "No saved profiles"
            description: "Use “Save Current…” to keep the current settings"
            leading: Kirigami.Icon { source: "bookmarks"; implicitWidth: Kirigami.Units.iconSizes.smallMedium; implicitHeight: implicitWidth }
        }
        Repeater {
            model: page.profiles
            delegate: FormRow {
                required property var modelData
                text: modelData.name
                textItem.textFormat: Text.PlainText
                description: modelData.summary + (modelData.compatible ? "" : " · other model")
                leading: Kirigami.Icon {
                    source: modelData.isDefault ? "starred-symbolic" : "bookmarks"
                    implicitWidth: Kirigami.Units.iconSizes.smallMedium
                    implicitHeight: implicitWidth
                }
                trailing: RowLayout {
                    spacing: Kirigami.Units.smallSpacing
                    QQC2.Button {
                        text: "Load"
                        enabled: page.backend.connected
                        onClicked: page.backend.loadProfile(modelData.name)
                    }
                    QQC2.ToolButton {
                        icon.name: "overflow-menu"
                        onClicked: menu.popup()
                        Accessible.name: "More actions for " + modelData.name
                        QQC2.ToolTip.visible: hovered
                        QQC2.ToolTip.text: "More"
                        QQC2.Menu {
                            id: menu
                            QQC2.MenuItem {
                                text: "Rename…"
                                icon.name: "edit-rename"
                                onTriggered: page.app.askName("Rename Profile", modelData.name, "Rename",
                                                              n => page.backend.renameProfile(modelData.name, n))
                            }
                            QQC2.MenuItem {
                                text: "Duplicate"
                                icon.name: "edit-copy"
                                onTriggered: page.backend.duplicateProfile(modelData.name)
                            }
                            QQC2.MenuItem {
                                text: "Export…"
                                icon.name: "document-export"
                                onTriggered: {
                                    page.exportName = modelData.name;
                                    exportDialog.currentFolder = StandardPaths.writableLocation(StandardPaths.DocumentsLocation);
                                    exportDialog.selectedFile = exportDialog.currentFolder + "/" + encodeURIComponent(modelData.name) + ".json";
                                    exportDialog.open();
                                }
                            }
                            QQC2.MenuSeparator {}
                            QQC2.MenuItem {
                                text: "Delete…"
                                icon.name: "edit-delete"
                                onTriggered: page.app.confirm("Delete Profile?",
                                    "“" + modelData.name + "” will be removed from this computer. The mouse is not changed.",
                                    "Delete", "edit-delete", () => page.backend.deleteProfile(modelData.name))
                            }
                        }
                    }
                }
            }
        }
    }

    Card {
        Combo {
            text: "Default profile"
            description: "Loaded automatically when the mouse connects (not written until you apply)"
            model: ["None"].concat(page.names)
            selectedIndex: {
                if (!page.prof || !page.prof.defaultProfile) return 0;
                const i = page.names.indexOf(page.prof.defaultProfile);
                return i < 0 ? -1 : i + 1;
            }
            onChosen: i => page.backend.setDefaultProfile(i === 0 ? "" : page.names[i - 1])
        }
    }

    SectionHeader {
        title: "Per-Application Profiles"
        description: "Switch profile when a given application is focused. On Wayland, applications cannot see which window is active, so automatic switching only works on X11 sessions."
        StatusPill { kind: "experimental"; text: "Experimental" }
        StatusPill { kind: "info"; text: "Saved only" }
    }
    Kirigami.InlineMessage {
        Layout.fillWidth: true
        visible: true
        type: Kirigami.MessageType.Information
        text: page.backend.experimental
              ? "Rules are saved now; automatic switching is not active yet."
              : "Enable experimental features in the main menu to edit rules. Rules are saved only; automatic switching is not active yet."
    }
    Card {
        enabled: page.backend.experimental
        Repeater {
            model: page.prof ? page.prof.rules : []
            delegate: FormRow {
                required property var modelData
                required property int index
                text: modelData.pattern
                textItem.textFormat: Text.PlainText
                description: "Profile to load"
                leading: Kirigami.Icon { source: "preferences-desktop-apps"; implicitWidth: Kirigami.Units.iconSizes.smallMedium; implicitHeight: implicitWidth }
                trailing: RowLayout {
                    spacing: Kirigami.Units.smallSpacing
                    QQC2.ComboBox {
                        id: ruleCombo
                        model: page.names
                        currentIndex: page.names.indexOf(modelData.profile)
                        onActivated: i => {
                            page.backend.setAppRuleProfile(index, page.names[i]);
                            currentIndex = Qt.binding(() => page.names.indexOf(modelData.profile));
                        }
                        Accessible.name: "Profile to load"
                    }
                    QQC2.ToolButton {
                        icon.name: "edit-delete"
                        onClicked: page.backend.removeAppRule(index)
                        Accessible.name: "Remove rule"
                    }
                }
            }
        }
        FormCard.AbstractFormDelegate {
            background: null
            contentItem: RowLayout {
                spacing: Kirigami.Units.largeSpacing
                QQC2.TextField {
                    id: ruleField
                    Layout.fillWidth: true
                    placeholderText: "Application id or pattern, e.g. org.mozilla.*"
                    onAccepted: if (text.trim().length > 0) { page.backend.addAppRule(text); text = ""; }
                    Accessible.name: "New rule pattern"
                }
                QQC2.Button {
                    icon.name: "list-add"
                    text: "Add Rule"
                    enabled: ruleField.text.trim().length > 0
                    onClicked: ruleField.accepted()
                }
            }
        }
    }
}
