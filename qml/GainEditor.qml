import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Flat gain editor.
ColumnLayout {
    id: editor

    property var effect: null
    signal modified()

    function set(v) {
        v = Math.round(v * 10) / 10
        if (v === editor.effect.gainDb) return
        editor.effect.gainDb = v
        editor.effect = Object.assign({}, editor.effect)
        editor.modified()
    }

    RowLayout {
        Layout.fillWidth: true
        Label { text: qsTr("Gain:") }
        Slider {
            Layout.fillWidth: true
            from: -60; to: 24; stepSize: 0.1
            value: editor.effect ? editor.effect.gainDb : 0
            onMoved: editor.set(value)
            wheelEnabled: activeFocus
        }
        DoubleSpinBox {
            realFrom: -60; realTo: 24; realStep: 0.5; decimals: 1; suffix: "dB"
            realValue: editor.effect ? editor.effect.gainDb : 0
            onRealValueModified: (v) => editor.set(v)
        }
    }
    Hint {
        Layout.fillWidth: true
        text: qsTr("Positive values can clip. Use a limiter plugin after large boosts.")
    }
    Item { Layout.fillHeight: true }
}
