import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import org.pwfx

// Parametric equalizer editor.
ColumnLayout {
    id: editor

    property var effect: null
    property int selectedBand: -1
    readonly property int bandCount: effect && effect.bands ? effect.bands.length : 0
    signal modified()

    readonly property var types: [
        { text: qsTr("Peaking"), value: "peaking" },
        { text: qsTr("Low shelf"), value: "lowshelf" },
        { text: qsTr("High shelf"), value: "highshelf" },
        { text: qsTr("Low pass"), value: "lowpass" },
        { text: qsTr("High pass"), value: "highpass" },
        { text: qsTr("Notch"), value: "notch" },
        { text: qsTr("Band pass"), value: "bandpass" },
        { text: qsTr("All pass"), value: "allpass" }
    ]

    function hasGain(t) { return t === "peaking" || t === "lowshelf" || t === "highshelf" }

    // Reassigning the object notifies bindings (and the graph) of in-place edits.
    function touch() {
        effect = Object.assign({}, effect)
        modified()
    }

    function setBand(i, key, value) {
        const b = Object.assign({}, effect.bands[i])
        b[key] = value
        const bands = effect.bands.slice()
        bands[i] = b
        effect.bands = bands
        selectedBand = i
        touch()
    }

    function addBand() {
        const bands = effect.bands.slice()
        let f = bands.length ? bands[bands.length - 1].freq * 2 : 1000
        if (f > 20000) f = 1000
        bands.push({ type: "peaking", freq: f, gain: 0, q: 1, enabled: true })
        effect.bands = bands
        selectedBand = bands.length - 1
        touch()
    }

    function removeBand() {
        if (selectedBand < 0 || selectedBand >= bandCount) return
        const bands = effect.bands.slice()
        bands.splice(selectedBand, 1)
        effect.bands = bands
        selectedBand = Math.min(selectedBand, bands.length - 1)
        touch()
    }

    function graphicPreset() {
        const bands = []
        for (const f of [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000])
            bands.push({ type: "peaking", freq: f, gain: 0, q: 1.41, enabled: true })
        effect.bands = bands
        effect.preamp = 0
        selectedBand = -1
        touch()
    }

    function flatten() {
        effect.bands = effect.bands.map(b => Object.assign({}, b, { gain: hasGain(b.type) ? 0 : b.gain }))
        effect.preamp = 0
        touch()
    }

    onEffectChanged: if (selectedBand >= bandCount) selectedBand = bandCount - 1

    EqGraph {
        Layout.fillWidth: true
        Layout.preferredHeight: 210
        Layout.minimumHeight: 140
        effect: editor.effect
        selectedBand: editor.selectedBand
        onBandClicked: (b) => editor.selectedBand = b
    }

    RowLayout {
        Layout.fillWidth: true
        Label { text: qsTr("Preamp:") }
        DoubleSpinBox {
            realFrom: -30; realTo: 30; realStep: 0.5; decimals: 1; suffix: "dB"
            realValue: editor.effect ? editor.effect.preamp : 0
            onRealValueModified: (v) => { editor.effect.preamp = v; editor.touch() }
            ToolTip.text: qsTr("Gain before the bands. Lower it to avoid clipping when boosting.")
            ToolTip.visible: hovered
            ToolTip.delay: 600
        }
        Item { Layout.fillWidth: true }
        Button {
            text: qsTr("10-band graphic")
            icon.name: "view-media-equalizer"
            onClicked: {
                let hasGains = editor.effect.preamp !== 0
                for (const b of editor.effect.bands) hasGains = hasGains || b.gain !== 0
                if (hasGains) replaceDialog.open()
                else editor.graphicPreset()
            }
            ToolTip.text: qsTr("Replace the bands with a classic 10-band graphic equalizer")
            ToolTip.visible: hovered
            ToolTip.delay: 600
        }
        Button {
            text: qsTr("Flatten")
            icon.name: "edit-clear-all"
            onClicked: editor.flatten()
            ToolTip.text: qsTr("Set every band and the preamp to 0 dB")
            ToolTip.visible: hovered
            ToolTip.delay: 600
        }
        Button {
            text: qsTr("Import…")
            icon.name: "document-import"
            onClicked: importDialog.open()
            ToolTip.text: qsTr("Import an EqualizerAPO / AutoEq parametric EQ file")
            ToolTip.visible: hovered
            ToolTip.delay: 600
        }
        Button {
            text: qsTr("Export…")
            icon.name: "document-export"
            onClicked: exportDialog.open()
        }
    }

    // Column header
    RowLayout {
        Layout.fillWidth: true
        Layout.rightMargin: 14
        spacing: 4
        Label { text: qsTr("On"); Layout.preferredWidth: 40; horizontalAlignment: Text.AlignHCenter }
        Label { text: qsTr("Type"); Layout.preferredWidth: 140 }
        Label { text: qsTr("Frequency"); Layout.fillWidth: true; Layout.preferredWidth: 100 }
        Label { text: qsTr("Gain"); Layout.fillWidth: true; Layout.preferredWidth: 100 }
        Label { text: qsTr("Q"); Layout.fillWidth: true; Layout.preferredWidth: 100 }
    }

    Frame {
        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.minimumHeight: 100
        padding: 1

        ScrollView {
            id: scroll
            anchors.fill: parent
            clip: true
            contentWidth: availableWidth

            ColumnLayout {
                width: scroll.availableWidth
                spacing: 0

                Repeater {
                    model: editor.bandCount

                    delegate: Rectangle {
                        id: row
                        required property int index
                        readonly property var band: editor.effect.bands[index]
                        readonly property bool selected: index === editor.selectedBand

                        Layout.fillWidth: true
                        implicitHeight: rowLayout.implicitHeight + 4
                        color: selected ? Qt.rgba(palette.highlight.r, palette.highlight.g, palette.highlight.b, 0.25)
                                        : (index % 2 ? palette.alternateBase : "transparent")

                        TapHandler {
                            onTapped: editor.selectedBand = row.index
                        }

                        RowLayout {
                            id: rowLayout
                            anchors.fill: parent
                            anchors.margins: 2
                            spacing: 4

                            CheckBox {
                                Layout.preferredWidth: 40
                                checked: row.band.enabled
                                onToggled: editor.setBand(row.index, "enabled", checked)
                            }
                            ComboBox {
                                Layout.preferredWidth: 140
                                model: editor.types
                                textRole: "text"
                                valueRole: "value"
                                currentIndex: {
                                    for (let i = 0; i < editor.types.length; ++i)
                                        if (editor.types[i].value === row.band.type) return i
                                    return 0
                                }
                                onActivated: (i) => editor.setBand(row.index, "type", editor.types[i].value)
                                wheelEnabled: activeFocus
                            }
                            DoubleSpinBox {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 100
                                realFrom: 10; realTo: 24000; decimals: 1; suffix: "Hz"
                                realStep: Math.max(1, Math.round(row.band.freq * 0.05))
                                realValue: row.band.freq
                                onRealValueModified: (v) => editor.setBand(row.index, "freq", v)
                                onActiveFocusChanged: if (activeFocus) editor.selectedBand = row.index
                            }
                            DoubleSpinBox {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 100
                                realFrom: -30; realTo: 30; realStep: 0.5; decimals: 1; suffix: "dB"
                                enabled: editor.hasGain(row.band.type)
                                realValue: row.band.gain
                                onRealValueModified: (v) => editor.setBand(row.index, "gain", v)
                                onActiveFocusChanged: if (activeFocus) editor.selectedBand = row.index
                            }
                            DoubleSpinBox {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 100
                                realFrom: 0.05; realTo: 30; realStep: 0.05; decimals: 2
                                realValue: row.band.q
                                onRealValueModified: (v) => editor.setBand(row.index, "q", v)
                                onActiveFocusChanged: if (activeFocus) editor.selectedBand = row.index
                            }
                        }
                    }
                }
            }
        }
    }

    RowLayout {
        Button {
            text: qsTr("Add band")
            icon.name: "list-add"
            onClicked: editor.addBand()
        }
        Button {
            text: qsTr("Remove band")
            icon.name: "list-remove"
            enabled: editor.selectedBand >= 0 && editor.selectedBand < editor.bandCount
            onClicked: editor.removeBand()
        }
        Item { Layout.fillWidth: true }
    }

    MessageDialog {
        id: replaceDialog
        title: qsTr("Replace bands")
        text: qsTr("Replace the current bands with a flat 10-band graphic equalizer?")
        buttons: MessageDialog.Yes | MessageDialog.No
        onAccepted: editor.graphicPreset()
    }

    MessageDialog {
        id: importMessage
        buttons: MessageDialog.Ok
    }

    FileDialog {
        id: importDialog
        title: qsTr("Import parametric EQ")
        nameFilters: [qsTr("Text files (*.txt)"), qsTr("All files (*)")]
        onAccepted: {
            const r = JSON.parse(Backend.importEq(selectedFile.toString()))
            if (!r.ok) {
                importMessage.title = qsTr("Import failed")
                importMessage.text = r.message
                importMessage.open()
                return
            }
            editor.effect.bands = r.bands
            editor.effect.preamp = r.preamp
            editor.selectedBand = -1
            editor.touch()
            if (r.message.length) {
                importMessage.title = qsTr("Import")
                importMessage.text = r.message
                importMessage.open()
            }
        }
    }

    FileDialog {
        id: exportDialog
        title: qsTr("Export parametric EQ")
        fileMode: FileDialog.SaveFile
        nameFilters: [qsTr("Text files (*.txt)")]
        defaultSuffix: "txt"
        onAccepted: Backend.exportEq(selectedFile.toString(), JSON.stringify(editor.effect))
    }
}
