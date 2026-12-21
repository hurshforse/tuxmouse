// Form combo box that always shows `selectedIndex` (the backend's state):
// after a user choice the binding is restored, so a refused edit snaps back.
import QtQuick
import org.kde.kirigamiaddons.formcard as FormCard

FormCard.FormComboBoxDelegate {
    id: combo
    property int selectedIndex: 0
    signal chosen(int index)

    currentIndex: selectedIndex
    onActivated: index => {
        combo.chosen(index);
        combo.currentIndex = Qt.binding(() => combo.selectedIndex);
    }
}
