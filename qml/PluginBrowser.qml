import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.pwfx

// Lists installed LADSPA or LV2 plugins.
Dialog {
    id: dialog

    property bool lv2: false
    property var plugins: []
    property bool scanned: false
    property int current: -1
    property string details: ""
    signal chosen(var info)

    readonly property var filtered: {
        const q = search.text.toLowerCase()
        const out = []
        for (let i = 0; i < plugins.length; ++i) {
            const p = plugins[i]
            if (!q.length || p.name.toLowerCase().includes(q) || p.label.toLowerCase().includes(q)
                    || p.plugin.toLowerCase().includes(q))
                out.push(i)
        }
        return out
    }
    readonly property var info: current >= 0 && current < plugins.length ? plugins[current] : null
    readonly property bool usable: info !== null && info.detailsLoaded && info.audioIn.length > 0 && info.audioOut.length > 0

    title: lv2 ? qsTr("LV2 Plugins") : qsTr("LADSPA Plugins")
    modal: true
    anchors.centerIn: parent
    width: Math.min(parent ? parent.width - 40 : 800, 820)
    height: Math.min(parent ? parent.height - 40 : 600, 600)
    standardButtons: Dialog.Ok | Dialog.Cancel

    Component.onCompleted: standardButton(Dialog.Ok).enabled = Qt.binding(() => dialog.usable)

    onOpened: {
        search.forceActiveFocus()
        if (!scanned) {
            details = qsTr("Scanning plugins…")
            scanTimer.start()
        }
    }

    onAccepted: if (usable) chosen(info)

    function select(i) {
        current = i
        const p = plugins[i]
        if (p.lv2 && !p.detailsLoaded) {
            const r = JSON.parse(Backend.lv2Details(p.plugin))
            if (!r.ok) {
                details = r.error
                return
            }
            r.info.name = p.name
            const copy = plugins.slice()
            copy[i] = r.info
            plugins = copy
        }
        const q = plugins[i]
        let d = "<b>" + q.name.replace(/&/g, "&amp;").replace(/</g, "&lt;") + "</b>"
        if (q.maker.length) d += " — " + q.maker.replace(/</g, "&lt;")
        const list = l => l.length ? l.join(", ").replace(/</g, "&lt;") : qsTr("none")
        d += "<br>" + qsTr("Audio inputs:") + " " + list(q.audioIn)
        d += "<br>" + qsTr("Audio outputs:") + " " + list(q.audioOut)
        d += "<br>" + qsTr("Controls:") + " " + list(q.controls.map(c => c.name))
        if (!q.audioIn.length || !q.audioOut.length)
            d += "<br><br>" + qsTr("This plugin has no audio input or output and cannot be used in an effect chain.")
        details = d
    }

    Timer {
        id: scanTimer
        interval: 50
        onTriggered: {
            dialog.plugins = JSON.parse(Backend.scanPlugins(dialog.lv2))
            dialog.plugins.sort((a, b) => a.name.localeCompare(b.name))
            dialog.plugins = dialog.plugins.slice()
            dialog.scanned = true
            dialog.details = dialog.plugins.length
                ? qsTr("Plugins found: %1. Select one to see its ports.").arg(dialog.plugins.length)
                : Backend.pluginHelp(dialog.lv2)
        }
    }

    ColumnLayout {
        anchors.fill: parent

        TextField {
            id: search
            Layout.fillWidth: true
            placeholderText: qsTr("Search…")
            Keys.onDownPressed: if (dialog.filtered.length) { list.forceActiveFocus(); dialog.select(dialog.filtered[0]) }
            Keys.onReturnPressed: if (dialog.filtered.length) { list.forceActiveFocus(); dialog.select(dialog.filtered[0]) }
        }

        Frame {
            Layout.fillWidth: true
            Layout.fillHeight: true
            padding: 1

            ListView {
                id: list
                anchors.fill: parent
                clip: true
                model: dialog.filtered
                ScrollBar.vertical: ScrollBar {}
                keyNavigationEnabled: true
                currentIndex: dialog.filtered.indexOf(dialog.current)

                Keys.onUpPressed: if (currentIndex > 0) dialog.select(dialog.filtered[currentIndex - 1])
                Keys.onDownPressed: if (currentIndex < count - 1) dialog.select(dialog.filtered[currentIndex + 1])

                delegate: ItemDelegate {
                    id: d
                    required property var modelData
                    readonly property var p: dialog.plugins[modelData]
                    width: ListView.view.width
                    highlighted: modelData === dialog.current
                    text: p.name + "\n" + (dialog.lv2 ? p.plugin : p.label + "  ·  " + p.plugin.split("/").pop())
                    onClicked: dialog.select(modelData)
                    onDoubleClicked: { dialog.select(modelData); if (dialog.usable) dialog.accept() }
                }
            }
        }

        Label {
            Layout.fillWidth: true
            Layout.preferredHeight: Math.max(implicitHeight, 70)
            text: dialog.details
            textFormat: Text.StyledText
            wrapMode: Text.WordWrap
            verticalAlignment: Text.AlignTop
        }
    }
}
