import QtQuick
import QtQuick.Controls

// A SpinBox for real numbers. Set realValue/realFrom/realTo; listen to realValueModified.
// Not named DoubleSpinBox: Qt 6.11 added a control with that name, and it would
// shadow this one.
SpinBox {
    id: control

    property int decimals: 1
    property real realValue: 0
    property real realFrom: 0
    property real realTo: 100
    property real realStep: 1
    property string suffix: ""
    readonly property real factor: Math.pow(10, decimals)

    signal realValueModified(real value)

    editable: true
    from: Math.round(realFrom * factor)
    to: Math.round(realTo * factor)
    stepSize: Math.max(1, Math.round(realStep * factor))
    value: Math.round(realValue * factor)

    validator: RegularExpressionValidator {
        regularExpression: /\s*[-+]?[0-9]*[.,]?[0-9]*\s*[a-zA-Z%]*\s*/
    }

    textFromValue: function (v, locale) {
        return (v / factor).toFixed(decimals) + (suffix.length ? " " + suffix : "")
    }

    valueFromText: function (text, locale) {
        const n = parseFloat(text.replace(",", "."))
        return isNaN(n) ? value : Math.round(n * factor)
    }

    onValueModified: realValueModified(value / factor)

    // Don't change values while scrolling past an unfocused field.
    wheelEnabled: activeFocus
}
