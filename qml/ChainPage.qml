import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import org.pwfx

// Settings and effects of one chain.
Pane {
    id: page

    property var chain: null
    property int chainIndex: -1
    property var devices: []
    property int selectedEffect: -1

    readonly property bool isOutput: chain ? chain.direction !== "input" : true
    readonly property var effects: chain ? chain.effects : []
    readonly property var currentEffect: selectedEffect >= 0 && selectedEffect < effects.length ? effects[selectedEffect] : null
    readonly property string currentKind: currentEffect ? currentEffect.kind : ""

    padding: 6

    // Called after every change; restarts the chain shortly after when "Apply automatically" is on.
    function edited() {
        if (Backend.autoApply && chain && chain.enabled)
            applyTimer.restart()
    }

    function loadEffect() {
        if (editorLoader.item && selectedEffect >= 0)
            editorLoader.item.effect = JSON.parse(Backend.effectJson(chainIndex, selectedEffect))
    }

    function pushEffect() {
        if (!editorLoader.item || selectedEffect < 0)
            return
        Backend.updateEffect(chainIndex, selectedEffect, JSON.stringify(editorLoader.item.effect))
        edited()
    }

    function addEffect(kind) {
        const i = Backend.addEffect(chainIndex, kind)
        if (i >= 0) {
            selectedEffect = i
            loadEffect()
        }
        edited()
    }

    onChainIndexChanged: {
        selectedEffect = effects.length > 0 ? 0 : -1
        loadEffect()
    }
    onSelectedEffectChanged: loadEffect()
    onEffectsChanged: {
        if (selectedEffect >= effects.length)
            selectedEffect = effects.length - 1
    }

    Timer {
        id: applyTimer
        interval: 700
        onTriggered: Backend.apply(page.chainIndex)
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 8

        GroupBox {
            title: qsTr("Device")
            Layout.fillWidth: true

            GridLayout {
                anchors.fill: parent
                columns: 2
                columnSpacing: 10

                Label { text: qsTr("Name:"); Layout.alignment: Qt.AlignRight }
                TextField {
                    Layout.fillWidth: true
                    text: page.chain ? page.chain.name : ""
                    placeholderText: qsTr("Name shown in the volume applet")
                    onEditingFinished: {
                        if (page.chain && text !== page.chain.name) {
                            Backend.setChainField(page.chainIndex, "name", text)
                            page.edited()
                        }
                    }
                }

                Label { text: qsTr("Type:"); Layout.alignment: Qt.AlignRight }
                ComboBox {
                    Layout.fillWidth: true
                    model: [qsTr("Output (virtual speaker)"), qsTr("Input (virtual microphone)")]
                    currentIndex: page.isOutput ? 0 : 1
                    onActivated: (i) => {
                        Backend.setChainField(page.chainIndex, "direction", i === 1 ? "input" : "output")
                        page.edited()
                    }
                }

                Label { text: page.isOutput ? qsTr("Plays to:") : qsTr("Records from:"); Layout.alignment: Qt.AlignRight }
                RowLayout {
                    Layout.fillWidth: true
                    ComboBox {
                        id: deviceCombo
                        Layout.fillWidth: true
                        textRole: "text"
                        valueRole: "value"
                        model: {
                            const out = [{ text: page.isOutput ? qsTr("Default output device") : qsTr("Default input device"), value: "" }]
                            let found = !page.chain || page.chain.target === ""
                            for (const d of page.devices) {
                                if (d.isSink !== page.isOutput)
                                    continue
                                out.push({ text: d.description, value: d.name })
                                if (page.chain && d.name === page.chain.target)
                                    found = true
                            }
                            if (!found)
                                out.push({ text: qsTr("%1 (not connected)").arg(page.chain.target), value: page.chain.target })
                            return out
                        }
                        currentIndex: {
                            if (!page.chain)
                                return 0
                            for (let i = 0; i < model.length; ++i)
                                if (model[i].value === page.chain.target)
                                    return i
                            return 0
                        }
                        onActivated: (i) => {
                            Backend.setChainField(page.chainIndex, "target", model[i].value)
                            page.edited()
                        }
                    }
                    ToolButton {
                        icon.name: "view-refresh"
                        text: qsTr("Refresh")
                        display: AbstractButton.IconOnly
                        onClicked: Backend.refreshDevices()
                        ToolTip.text: qsTr("Refresh device list")
                        ToolTip.visible: hovered
                        ToolTip.delay: 600
                    }
                }

                Label { text: qsTr("Channels:"); Layout.alignment: Qt.AlignRight }
                ComboBox {
                    Layout.fillWidth: true
                    textRole: "text"
                    valueRole: "value"
                    model: [
                        { text: qsTr("Mono"), value: "mono" },
                        { text: qsTr("Stereo"), value: "stereo" },
                        { text: qsTr("5.1 surround"), value: "5.1" },
                        { text: qsTr("7.1 surround"), value: "7.1" }
                    ]
                    currentIndex: {
                        const v = page.chain ? page.chain.channels : "stereo"
                        for (let i = 0; i < model.length; ++i)
                            if (model[i].value === v)
                                return i
                        return 1
                    }
                    onActivated: (i) => {
                        Backend.setChainField(page.chainIndex, "channels", model[i].value)
                        page.edited()
                    }
                }
            }
        }

        GroupBox {
            title: qsTr("Effects")
            Layout.fillWidth: true
            Layout.fillHeight: true

            SplitView {
                anchors.fill: parent

                ColumnLayout {
                    SplitView.preferredWidth: 250
                    SplitView.minimumWidth: 180

                    Frame {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        padding: 1

                        ListView {
                            id: effectList
                            anchors.fill: parent
                            clip: true
                            model: page.effects
                            ScrollBar.vertical: ScrollBar {}

                            delegate: ItemDelegate {
                                id: fxDelegate
                                required property var modelData
                                required property int index
                                width: ListView.view.width
                                highlighted: index === page.selectedEffect
                                onClicked: page.selectedEffect = index
                                ToolTip.text: modelData.typeName
                                ToolTip.visible: hovered
                                ToolTip.delay: 800

                                contentItem: RowLayout {
                                    spacing: 6
                                    CheckBox {
                                        checked: fxDelegate.modelData.enabled
                                        onToggled: {
                                            // This delegate is recreated by the update, so keep what we need.
                                            const p = page
                                            Backend.setEffectEnabled(p.chainIndex, fxDelegate.index, checked)
                                            p.edited()
                                        }
                                        ToolTip.text: qsTr("Untick to bypass this effect")
                                        ToolTip.visible: hovered
                                        ToolTip.delay: 600
                                    }
                                    ColumnLayout {
                                        spacing: 0
                                        Layout.fillWidth: true
                                        Label {
                                            text: fxDelegate.modelData.name
                                            elide: Text.ElideRight
                                            Layout.fillWidth: true
                                            color: fxDelegate.highlighted ? fxDelegate.palette.highlightedText : fxDelegate.palette.text
                                        }
                                        Label {
                                            text: fxDelegate.modelData.summary
                                            elide: Text.ElideRight
                                            opacity: 0.7
                                            font.pointSize: Qt.application.font.pointSize * 0.9
                                            Layout.fillWidth: true
                                            color: fxDelegate.highlighted ? fxDelegate.palette.highlightedText : fxDelegate.palette.text
                                        }
                                    }
                                }
                            }
                        }
                    }

                    RowLayout {
                        ToolButton {
                            icon.name: "list-add"
                            text: qsTr("Add")
                            display: AbstractButton.TextBesideIcon
                            onClicked: addMenu.popup()
                            Menu {
                                id: addMenu
                                MenuItem { text: qsTr("Equalizer"); icon.name: "view-media-equalizer"; onTriggered: page.addEffect("eq") }
                                MenuItem { text: qsTr("Impulse response"); icon.name: "audio-x-generic"; onTriggered: page.addEffect("convolver") }
                                MenuItem { text: qsTr("Gain"); icon.name: "audio-volume-high"; onTriggered: page.addEffect("gain") }
                                MenuItem { text: qsTr("Delay"); icon.name: "chronometer"; onTriggered: page.addEffect("delay") }
                                MenuSeparator {}
                                MenuItem { text: qsTr("LADSPA plugin"); icon.name: "plugins"; onTriggered: page.addEffect("ladspa") }
                                MenuItem { text: qsTr("LV2 plugin"); icon.name: "plugins"; onTriggered: page.addEffect("lv2") }
                            }
                        }
                        ToolButton {
                            icon.name: "list-remove"
                            text: qsTr("Remove")
                            display: AbstractButton.TextBesideIcon
                            enabled: page.currentEffect !== null
                            onClicked: {
                                Backend.removeEffect(page.chainIndex, page.selectedEffect)
                                page.loadEffect()
                                page.edited()
                            }
                        }
                        Item { Layout.fillWidth: true }
                        ToolButton {
                            icon.name: "go-up"
                            text: "↑"
                            display: AbstractButton.IconOnly
                            enabled: page.selectedEffect > 0
                            onClicked: {
                                Backend.moveEffect(page.chainIndex, page.selectedEffect, page.selectedEffect - 1)
                                page.selectedEffect -= 1
                                page.edited()
                            }
                            ToolTip.text: qsTr("Move up")
                            ToolTip.visible: hovered
                            ToolTip.delay: 600
                        }
                        ToolButton {
                            icon.name: "go-down"
                            text: "↓"
                            display: AbstractButton.IconOnly
                            enabled: page.selectedEffect >= 0 && page.selectedEffect < page.effects.length - 1
                            onClicked: {
                                Backend.moveEffect(page.chainIndex, page.selectedEffect, page.selectedEffect + 1)
                                page.selectedEffect += 1
                                page.edited()
                            }
                            ToolTip.text: qsTr("Move down")
                            ToolTip.visible: hovered
                            ToolTip.delay: 600
                        }
                    }
                }

                StackLayout {
                    SplitView.fillWidth: true
                    currentIndex: page.currentEffect ? 1 : 0

                    Hint {
                        text: qsTr("Add an effect with the Add button, or select one to edit it.")
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }

                    Pane {
                        padding: 0
                        leftPadding: 8
                        background: null

                        ColumnLayout {
                            anchors.fill: parent

                            RowLayout {
                                Layout.fillWidth: true
                                Label {
                                    text: page.currentEffect ? page.currentEffect.typeName : ""
                                    font.bold: true
                                }
                                TextField {
                                    Layout.fillWidth: true
                                    placeholderText: qsTr("Custom name (optional)")
                                    text: page.currentEffect ? page.currentEffect.title : ""
                                    onEditingFinished: {
                                        if (page.currentEffect && text !== page.currentEffect.title)
                                            Backend.setEffectTitle(page.chainIndex, page.selectedEffect, text)
                                    }
                                }
                            }

                            Loader {
                                id: editorLoader
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                sourceComponent: {
                                    switch (page.currentKind) {
                                    case "eq": return eqEditor
                                    case "convolver": return convolverEditor
                                    case "delay": return delayEditor
                                    case "gain": return gainEditor
                                    case "ladspa": return ladspaEditor
                                    case "lv2": return lv2Editor
                                    }
                                    return null
                                }
                                onLoaded: page.loadEffect()
                            }

                            Connections {
                                target: editorLoader.item
                                ignoreUnknownSignals: true
                                function onModified() { page.pushEffect() }
                            }
                        }
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                width: 10
                height: 10
                radius: 5
                color: {
                    if (!page.chain || !page.chain.enabled) return page.palette.mid
                    if (page.chain.state === "failed") return "#da4453"
                    if (page.chain.dirty) return "#f67400"
                    if (page.chain.state === "active") return "#27ae60"
                    return page.palette.mid
                }
            }
            Label {
                Layout.fillWidth: true
                elide: Text.ElideRight
                text: {
                    const c = page.chain
                    if (!c) return ""
                    if (!c.enabled) return qsTr("Off. Tick “Active” to start this chain.")
                    if (c.state === "failed") return qsTr("The chain failed to start. See More → Show Service Log.")
                    if (c.dirty) return qsTr("Changes not applied yet.")
                    if (c.state === "active") return qsTr("Running as “%1”.").arg(c.nodeName)
                    if (c.state === "activating") return qsTr("Starting…")
                    return qsTr("Not running.")
                }
            }
            CheckBox {
                text: qsTr("Active")
                checked: page.chain ? page.chain.enabled : false
                onToggled: Backend.setActive(page.chainIndex, checked)
                ToolTip.text: qsTr("Run this chain now and every time you log in")
                ToolTip.visible: hovered
                ToolTip.delay: 600
            }
            CheckBox {
                text: qsTr("Apply automatically")
                checked: Backend.autoApply
                onToggled: {
                    Backend.autoApply = checked
                    if (checked && page.chain && page.chain.enabled && page.chain.dirty)
                        Backend.apply(page.chainIndex)
                }
                ToolTip.text: qsTr("Restart the chain shortly after every change. Audio through it drops out briefly while it restarts.")
                ToolTip.visible: hovered
                ToolTip.delay: 600
            }
            Button {
                text: qsTr("More")
                icon.name: "overflow-menu"
                onClicked: moreMenu.popup()
                Menu {
                    id: moreMenu
                    MenuItem {
                        text: qsTr("Show Generated Configuration…")
                        icon.name: "text-x-generic"
                        onTriggered: configDialog.open()
                    }
                    MenuItem {
                        text: qsTr("Show Service Log…")
                        icon.name: "view-list-text"
                        onTriggered: {
                            const log = Backend.serviceLog(page.chainIndex)
                            logDialog.text = log.trim().length ? log : qsTr("No log entries.")
                            logDialog.open()
                        }
                    }
                    MenuItem {
                        text: qsTr("Save as Drop-in…")
                        icon.name: "document-save-as"
                        onTriggered: dropInDialog.open()
                    }
                }
            }
            Button {
                text: qsTr("Make Default")
                icon.name: "favorite"
                enabled: page.chain !== null && page.chain.enabled && page.chain.state === "active"
                onClicked: Backend.makeDefault(page.chainIndex)
                ToolTip.text: page.isOutput ? qsTr("Use this chain as the default output device") : qsTr("Use this chain as the default input device")
                ToolTip.visible: hovered
                ToolTip.delay: 600
            }
            Button {
                text: qsTr("Apply")
                icon.name: "dialog-ok-apply"
                highlighted: enabled
                enabled: page.chain !== null && (page.chain.dirty || page.chain.state === "failed"
                                                 || (page.chain.enabled && page.chain.state === "inactive"))
                onClicked: {
                    applyTimer.stop()
                    Backend.apply(page.chainIndex)
                }
            }
        }
    }

    Component { id: eqEditor; EqEditor {} }
    Component { id: convolverEditor; ConvolverEditor {} }
    Component { id: delayEditor; DelayEditor {} }
    Component { id: gainEditor; GainEditor {} }
    Component { id: ladspaEditor; PluginEditor { lv2: false } }
    Component { id: lv2Editor; PluginEditor { lv2: true } }

    TextDialog {
        id: configDialog
        parent: Overlay.overlay
        title: page.chain ? qsTr("Configuration — %1").arg(page.chain.name) : ""
        info: page.chain ? qsTr("Service %1 runs: pipewire -c %2").arg("pwfx@" + page.chain.id).arg(Backend.configPath(page.chainIndex)) : ""
        onAboutToShow: text = Backend.configText(page.chainIndex)

        Button {
            text: qsTr("Copy")
            icon.name: "edit-copy"
            onClicked: configDialog.copyAll()
        }
    }

    TextDialog {
        id: logDialog
        parent: Overlay.overlay
        title: page.chain ? qsTr("Service Log — %1").arg(page.chain.name) : ""
    }

    FileDialog {
        id: dropInDialog
        title: qsTr("Save Drop-in")
        fileMode: FileDialog.SaveFile
        nameFilters: [qsTr("PipeWire config (*.conf)")]
        defaultSuffix: "conf"
        onAccepted: Backend.saveDropIn(page.chainIndex, selectedFile.toString())
    }
}
