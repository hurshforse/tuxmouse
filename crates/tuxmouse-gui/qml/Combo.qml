// Form combo box that always shows `selectedIndex` (the backend's state):
// after a user choice the binding is restored, so a refused edit snaps back.
// Re-picking the shown item is not a choice (it would reset dependent values)
// unless `reselect` is set; use -1 for `selectedIndex` when no item matches.
import QtQuick
import org.kde.kirigamiaddons.formcard as FormCard

FormCard.FormComboBoxDelegate {
    id: combo
    property int selectedIndex: 0
    property bool reselect: false
    signal chosen(int index)

    currentIndex: selectedIndex
    onActivated: index => {
        if (combo.reselect || index !== combo.selectedIndex)
            combo.chosen(index);
        combo.currentIndex = Qt.binding(() => combo.selectedIndex);
    }
}
