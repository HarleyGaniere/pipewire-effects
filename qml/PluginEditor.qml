import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import org.pwfx

// LADSPA or LV2 plugin editor.
ColumnLayout {
    id: editor

    property bool lv2: false
    property var effect: null
    signal modified()

    readonly property int controlCount: effect && effect.controls ? effect.controls.length : 0

    function touch() {
        effect = Object.assign({}, effect)
        modified()
    }

    function splitPorts(text) {
        return text.split(",").map(s => s.trim()).filter(s => s.length > 0)
    }

    function setControl(i, key, value) {
        const controls = effect.controls.slice()
        const c = Object.assign({}, controls[i])
        c[key] = value
        controls[i] = c
        effect.controls = controls
        touch()
    }

    function fmt(v) {
        return Math.abs(v) >= 1e5 ? v.toExponential(2) : String(Math.round(v * 10000) / 10000)
    }

    readonly property string warning: {
        if (!effect) return ""
        if (!effect.plugin.length) return qsTr("Choose a plugin with “Browse plugins…” or enter it by hand.")
        if (!effect.audioIn.length || !effect.audioOut.length)
            return qsTr("⚠ The plugin needs at least one audio input and one audio output, otherwise it is skipped.")
        const w = Math.min(effect.audioIn.length, effect.audioOut.length)
        if (w > 1)
            return qsTr("This plugin processes %1 channels per instance; one instance is created for each group of speakers.").arg(w)
        return ""
    }

    RowLayout {
        Layout.fillWidth: true
        Label {
            Layout.fillWidth: true
            text: editor.effect && editor.effect.pluginName.length ? editor.effect.pluginName : qsTr("No plugin selected")
            font.bold: true
            elide: Text.ElideRight
        }
        Button {
            text: qsTr("Browse plugins…")
            icon.name: "search"
            onClicked: browser.open()
        }
    }

    GridLayout {
        Layout.fillWidth: true
        columns: 2
        columnSpacing: 10

        Label { text: editor.lv2 ? qsTr("URI:") : qsTr("Library:"); Layout.alignment: Qt.AlignRight }
        TextField {
            Layout.fillWidth: true
            placeholderText: editor.lv2 ? qsTr("e.g. http://lsp-plug.in/plugins/lv2/compressor_stereo")
                                        : qsTr("e.g. /usr/lib/ladspa/sc4_1882.so")
            text: editor.effect ? editor.effect.plugin : ""
            onEditingFinished: if (editor.effect && text.trim() !== editor.effect.plugin) { editor.effect.plugin = text.trim(); editor.touch() }
        }

        Label { text: qsTr("Label:"); Layout.alignment: Qt.AlignRight; visible: !editor.lv2 }
        TextField {
            Layout.fillWidth: true
            visible: !editor.lv2
            placeholderText: qsTr("Plugin label inside the library")
            text: editor.effect ? editor.effect.label : ""
            onEditingFinished: if (editor.effect && text.trim() !== editor.effect.label) { editor.effect.label = text.trim(); editor.touch() }
        }

        Label { text: qsTr("Audio inputs:"); Layout.alignment: Qt.AlignRight }
        TextField {
            Layout.fillWidth: true
            placeholderText: qsTr("Comma separated port names")
            text: editor.effect ? editor.effect.audioIn.join(", ") : ""
            onEditingFinished: if (editor.effect && text !== editor.effect.audioIn.join(", ")) { editor.effect.audioIn = editor.splitPorts(text); editor.touch() }
        }

        Label { text: qsTr("Audio outputs:"); Layout.alignment: Qt.AlignRight }
        TextField {
            Layout.fillWidth: true
            placeholderText: qsTr("Comma separated port names")
            text: editor.effect ? editor.effect.audioOut.join(", ") : ""
            onEditingFinished: if (editor.effect && text !== editor.effect.audioOut.join(", ")) { editor.effect.audioOut = editor.splitPorts(text); editor.touch() }
        }
    }

    Hint {
        Layout.fillWidth: true
        text: editor.warning
        visible: text.length > 0
    }

    Label {
        text: qsTr("Controls")
        font.bold: true
        Layout.topMargin: 4
    }

    Frame {
        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.minimumHeight: 80
        padding: 1

        ScrollView {
            id: scroll
            anchors.fill: parent
            clip: true
            contentWidth: availableWidth

            ColumnLayout {
                width: scroll.availableWidth
                spacing: 0

                Hint {
                    visible: editor.controlCount === 0
                    text: qsTr("This plugin has no controls.")
                    padding: 8
                }

                Repeater {
                    model: editor.controlCount

                    delegate: Rectangle {
                        id: row
                        required property int index
                        readonly property var ctl: editor.effect.controls[index]

                        Layout.fillWidth: true
                        implicitHeight: rowLayout.implicitHeight + 4
                        color: index % 2 ? palette.alternateBase : "transparent"

                        RowLayout {
                            id: rowLayout
                            anchors.fill: parent
                            anchors.margins: 2
                            anchors.leftMargin: 6
                            spacing: 6

                            TextField {
                                Layout.preferredWidth: 200
                                Layout.fillWidth: true
                                text: row.ctl.name
                                background: null
                                onEditingFinished: if (text.trim() !== row.ctl.name) editor.setControl(row.index, "name", text.trim())
                            }
                            CheckBox {
                                visible: row.ctl.toggled
                                checked: row.ctl.value > 0.5
                                onToggled: editor.setControl(row.index, "value", checked ? 1 : 0)
                            }
                            Slider {
                                visible: !row.ctl.toggled && row.ctl.hasRange
                                Layout.fillWidth: true
                                Layout.preferredWidth: 200
                                from: row.ctl.min
                                to: row.ctl.max
                                stepSize: row.ctl.integer ? 1 : 0
                                value: row.ctl.value
                                wheelEnabled: activeFocus
                                onMoved: editor.setControl(row.index, "value", row.ctl.integer ? Math.round(value) : Math.round(value * 10000) / 10000)
                            }
                            TextField {
                                visible: !row.ctl.toggled
                                Layout.preferredWidth: 90
                                text: editor.fmt(row.ctl.value)
                                horizontalAlignment: Text.AlignRight
                                validator: DoubleValidator { notation: DoubleValidator.ScientificNotation; locale: "C" }
                                onEditingFinished: {
                                    const v = parseFloat(text)
                                    if (!isNaN(v) && v !== row.ctl.value) editor.setControl(row.index, "value", v)
                                }
                            }
                            Label {
                                Layout.preferredWidth: 110
                                opacity: 0.7
                                elide: Text.ElideRight
                                text: row.ctl.toggled ? qsTr("on / off")
                                      : row.ctl.hasRange ? editor.fmt(row.ctl.min) + " … " + editor.fmt(row.ctl.max) : ""
                            }
                            ToolButton {
                                icon.name: "edit-delete-remove"
                                text: "×"
                                display: AbstractButton.IconOnly
                                onClicked: {
                                    const controls = editor.effect.controls.slice()
                                    controls.splice(row.index, 1)
                                    editor.effect.controls = controls
                                    editor.touch()
                                }
                                ToolTip.text: qsTr("Remove this control")
                                ToolTip.visible: hovered
                                ToolTip.delay: 600
                            }
                        }
                    }
                }
            }
        }
    }

    RowLayout {
        Button {
            text: qsTr("Add control")
            icon.name: "list-add"
            onClicked: {
                const controls = editor.effect.controls.slice()
                controls.push({ name: qsTr("Control %1").arg(controls.length + 1), value: 0, min: -1e6, max: 1e6,
                                hasRange: false, toggled: false, integer: false })
                editor.effect.controls = controls
                editor.touch()
            }
        }
        Item { Layout.fillWidth: true }
        Button {
            text: qsTr("Reset to defaults")
            icon.name: "edit-undo"
            enabled: editor.effect !== null && editor.effect.plugin.length > 0
            onClicked: {
                const d = JSON.parse(Backend.pluginDefaults(editor.lv2 ? "lv2" : "ladspa", editor.effect.plugin, editor.effect.label))
                if (!d.length) {
                    resetMessage.open()
                    return
                }
                editor.effect.controls = d
                editor.touch()
            }
        }
    }

    MessageDialog {
        id: resetMessage
        title: qsTr("Reset")
        text: qsTr("Default values for this plugin are not available.")
        buttons: MessageDialog.Ok
    }

    PluginBrowser {
        id: browser
        parent: Overlay.overlay
        lv2: editor.lv2
        onChosen: (info) => {
            editor.effect.plugin = info.plugin
            editor.effect.label = info.label
            editor.effect.pluginName = info.name
            editor.effect.audioIn = info.audioIn
            editor.effect.audioOut = info.audioOut
            editor.effect.controls = info.controls
            editor.touch()
        }
    }
}
