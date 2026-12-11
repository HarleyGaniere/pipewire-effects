use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(QmlModule::new("org.pwfx").qml_files([
        "qml/Main.qml",
        "qml/ChainPage.qml",
        "qml/DoubleSpinBox.qml",
        "qml/EqEditor.qml",
        "qml/EqGraph.qml",
        "qml/ConvolverEditor.qml",
        "qml/DelayEditor.qml",
        "qml/GainEditor.qml",
        "qml/PluginEditor.qml",
        "qml/PluginBrowser.qml",
        "qml/TextDialog.qml",
        "qml/Hint.qml",
    ]))
    .qt_module("Quick")
    .qt_module("QuickControls2")
    .qt_module("Widgets")
    .files(["src/bridge.rs"])
    .build();
}
