import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import org.pwfx

ApplicationWindow {
    id: window

    width: 1120
    height: 760
    minimumWidth: 760
    minimumHeight: 520
    visible: true
    title: qsTr("PipeWire Effects")

    property var chains: JSON.parse(Backend.chainsJson)
    property var devices: JSON.parse(Backend.devicesJson)
    property int selected: -1
    readonly property var chain: selected >= 0 && selected < chains.length ? chains[selected] : null

    function newChain(direction) {
        newChainDialog.direction = direction
        newChainField.text = direction === "input" ? qsTr("Microphone with effects") : qsTr("Speakers with effects")
        newChainDialog.open()
        newChainField.selectAll()
        newChainField.forceActiveFocus()
    }

    Component.onCompleted: {
        Backend.refreshAll()
        if (chains.length > 0)
            selected = 0
    }

    onChainsChanged: {
        if (selected >= chains.length)
            selected = chains.length - 1
    }

    Connections {
        target: Backend
        function onShowMessage(title, text, details) {
            messageDialog.title = title
            messageDialog.text = text
            messageDialog.detailedText = details
            messageDialog.open()
        }
        function onStatus(text) {
            statusLabel.text = text
            statusTimer.restart()
        }
    }

    Timer {
        interval: 2500
        running: true
        repeat: true
        onTriggered: Backend.pollStates()
    }

    Timer {
        id: statusTimer
        interval: 6000
        onTriggered: statusLabel.text = ""
    }

    menuBar: MenuBar {
        Menu {
            title: qsTr("&File")
            Action {
                text: qsTr("New &Output Chain…")
                icon.name: "audio-speakers-symbolic"
                shortcut: StandardKey.New
                onTriggered: window.newChain("output")
            }
            Action {
                text: qsTr("New &Input Chain…")
                icon.name: "audio-input-microphone"
                onTriggered: window.newChain("input")
            }
            MenuSeparator {}
            Action {
                text: qsTr("&Refresh Devices")
                icon.name: "view-refresh"
                shortcut: StandardKey.Refresh
                onTriggered: Backend.refreshDevices()
            }
            Action {
                text: qsTr("Open Configuration &Folder")
                icon.name: "folder-open"
                onTriggered: Backend.openConfigDir()
            }
            MenuSeparator {}
            Action {
                text: qsTr("&Quit")
                icon.name: "application-exit"
                shortcut: StandardKey.Quit
                onTriggered: Qt.quit()
            }
        }
        Menu {
            title: qsTr("&Help")
            Action {
                text: qsTr("&About")
                icon.name: "help-about"
                onTriggered: aboutDialog.open()
            }
        }
    }

    SplitView {
        anchors.fill: parent
        orientation: Qt.Horizontal

        Pane {
            SplitView.preferredWidth: 270
            SplitView.minimumWidth: 200
            padding: 6

            ColumnLayout {
                anchors.fill: parent

                Label {
                    text: qsTr("Effect chains")
                    font.bold: true
                }

                Frame {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    padding: 1

                    ListView {
                        id: chainList
                        anchors.fill: parent
                        clip: true
                        model: window.chains
                        ScrollBar.vertical: ScrollBar {}

                        delegate: ItemDelegate {
                            id: chainDelegate
                            required property var modelData
                            required property int index
                            width: ListView.view.width
                            highlighted: index === window.selected
                            icon.name: modelData.direction === "input" ? "audio-input-microphone" : "audio-speakers-symbolic"
                            onClicked: window.selected = index

                            text: {
                                const c = modelData
                                let s = c.state === "active" ? qsTr("Running")
                                      : c.state === "activating" ? qsTr("Starting")
                                      : c.state === "failed" ? qsTr("Failed")
                                      : c.enabled ? qsTr("Stopped") : qsTr("Off")
                                if (c.enabled && c.dirty)
                                    s += qsTr(" · changes not applied")
                                return c.name + "\n" + s
                            }
                            ToolTip.text: modelData.nodeName
                            ToolTip.visible: hovered
                            ToolTip.delay: 800
                        }
                    }
                }

                RowLayout {
                    ToolButton {
                        icon.name: "list-add"
                        text: qsTr("Add")
                        display: AbstractButton.TextBesideIcon
                        onClicked: addChainMenu.popup()
                        ToolTip.text: qsTr("Add a chain")
                        ToolTip.visible: hovered
                        ToolTip.delay: 600
                        Menu {
                            id: addChainMenu
                            MenuItem {
                                text: qsTr("Output chain (virtual speaker)")
                                icon.name: "audio-speakers-symbolic"
                                onTriggered: window.newChain("output")
                            }
                            MenuItem {
                                text: qsTr("Input chain (virtual microphone)")
                                icon.name: "audio-input-microphone"
                                onTriggered: window.newChain("input")
                            }
                        }
                    }
                    ToolButton {
                        icon.name: "list-remove"
                        text: qsTr("Remove")
                        display: AbstractButton.TextBesideIcon
                        enabled: window.chain !== null
                        onClicked: removeDialog.open()
                    }
                    ToolButton {
                        icon.name: "edit-copy"
                        text: qsTr("Duplicate")
                        display: AbstractButton.TextBesideIcon
                        enabled: window.chain !== null
                        onClicked: window.selected = Backend.duplicateChain(window.selected)
                    }
                    Item { Layout.fillWidth: true }
                }
            }
        }

        StackLayout {
            SplitView.fillWidth: true
            currentIndex: window.chain ? 1 : 0

            Label {
                text: qsTr("Create an effect chain with the Add button.\n\n"
                           + "An output chain is a new virtual speaker: audio played to it is processed and sent "
                           + "to your real device. An input chain is a new virtual microphone that processes a real input.")
                wrapMode: Text.WordWrap
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                opacity: 0.6
                padding: 40
            }

            ChainPage {
                chain: window.chain
                chainIndex: window.selected
                devices: window.devices
            }
        }
    }

    footer: Pane {
        padding: 4
        leftPadding: 8
        Label {
            id: statusLabel
            width: parent.width
            elide: Text.ElideRight
        }
    }

    Dialog {
        id: newChainDialog
        property string direction: "output"
        title: direction === "input" ? qsTr("New Input Chain") : qsTr("New Output Chain")
        anchors.centerIn: parent
        modal: true
        standardButtons: Dialog.Ok | Dialog.Cancel
        width: 420

        ColumnLayout {
            anchors.fill: parent
            Label {
                text: qsTr("Name shown in the volume applet:")
            }
            TextField {
                id: newChainField
                Layout.fillWidth: true
                onAccepted: newChainDialog.accept()
            }
        }
        onAccepted: {
            if (newChainField.text.trim().length > 0)
                window.selected = Backend.addChain(direction, newChainField.text)
        }
    }

    MessageDialog {
        id: removeDialog
        title: qsTr("Remove Chain")
        text: window.chain ? qsTr("Remove “%1”?").arg(window.chain.name) : ""
        informativeText: qsTr("It is stopped and its configuration deleted.")
        buttons: MessageDialog.Yes | MessageDialog.No
        onAccepted: Backend.removeChain(window.selected)
    }

    MessageDialog {
        id: messageDialog
        buttons: MessageDialog.Ok
    }

    MessageDialog {
        id: aboutDialog
        title: qsTr("About PipeWire Effects")
        text: qsTr("PipeWire Effects %1").arg(Qt.application.version)
        informativeText: qsTr("Adds equalizers, impulse responses and LADSPA/LV2 plugins to PipeWire devices "
                              + "using the filter-chain module.\n\nEach chain runs as the systemd user service "
                              + "pwfx@<name> and starts together with PipeWire.\n\nConfiguration: %1")
                         .arg(Backend.configDir())
        buttons: MessageDialog.Ok
    }
}
