import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Delay editor.
ColumnLayout {
    id: editor

    property var effect: null
    signal modified()

    RowLayout {
        Label { text: qsTr("Delay:") }
        DoubleSpinBox {
            id: ms
            realFrom: 0; realTo: 10000; realStep: 1; decimals: 2; suffix: "ms"
            realValue: editor.effect ? editor.effect.delayMs : 0
            onRealValueModified: (v) => {
                editor.effect.delayMs = v
                editor.effect = Object.assign({}, editor.effect)
                editor.modified()
            }
        }
    }
    Hint {
        readonly property real v: editor.effect ? editor.effect.delayMs : 0
        text: qsTr("≈ %1 cm of sound travel, %2 samples at 48 kHz").arg((v * 34.3).toFixed(1)).arg(Math.round(v * 48))
    }
    Hint {
        Layout.fillWidth: true
        text: qsTr("Delays every channel, for example to line up audio with video or to align speakers at different distances.")
    }
    Item { Layout.fillHeight: true }
}
