import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Shows read-only monospace text, e.g. a generated config or a log.
Dialog {
    id: dialog

    property alias text: area.text
    property alias info: infoLabel.text
    default property alias extraButtons: buttonRow.data

    function copyAll() {
        area.selectAll()
        area.copy()
        area.deselect()
    }

    modal: true
    standardButtons: Dialog.Close
    width: Math.min(parent ? parent.width - 40 : 800, 860)
    height: Math.min(parent ? parent.height - 40 : 600, 620)
    anchors.centerIn: parent

    ColumnLayout {
        anchors.fill: parent

        Label {
            id: infoLabel
            Layout.fillWidth: true
            wrapMode: Text.WrapAnywhere
            visible: text.length > 0
            textFormat: Text.PlainText
        }

        ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true

            TextArea {
                id: area
                readOnly: true
                selectByMouse: true
                font.family: "monospace"
                wrapMode: TextEdit.NoWrap
            }
        }

        RowLayout {
            id: buttonRow
        }
    }
}
