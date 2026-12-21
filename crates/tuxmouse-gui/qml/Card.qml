// A rounded card filling the width of its layout (FormCard that always
// keeps its rounded corners).
import QtQuick
import QtQuick.Layouts
import org.kde.kirigamiaddons.formcard as FormCard

FormCard.FormCard {
    maximumWidth: Math.max(0, width - 2)
    Layout.fillWidth: true
}
