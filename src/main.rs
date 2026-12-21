mod bridge;
mod confgen;
mod eq;
mod host;
mod model;
mod pipewire;
mod plugins;

use cxx_qt_lib::{QQmlApplicationEngine, QQuickStyle, QString, QUrl};
use cxx_qt_lib_extras::QApplication;

/// Uses KDE's desktop style when the platform theme has not chosen one
/// (it normally does on Plasma), so controls look like Breeze widgets.
fn choose_style() {
    if std::env::var_os("QT_QUICK_CONTROLS_STYLE").is_some() || !QQuickStyle::name().is_empty() {
        return;
    }
    // Distribution layouts, then the KDE Flatpak runtime's.
    let kde_style = ["/usr/lib", "/usr/lib64", "/usr/lib/x86_64-linux-gnu", "/usr/lib/aarch64-linux-gnu"]
        .iter()
        .flat_map(|lib| ["qt6/qml", "qml"].map(|qml| format!("{lib}/{qml}/org/kde/desktop")))
        .any(|p| std::path::Path::new(&p).is_dir());
    QQuickStyle::set_style(&QString::from(if kde_style { "org.kde.desktop" } else { "Fusion" }));
}

fn main() {
    let mut app = QApplication::new();
    if let Some(mut app) = app.as_mut() {
        app.as_mut().set_application_name(&QString::from("pwfx"));
        app.as_mut().set_organization_name(&QString::from("pwfx"));
        app.as_mut().set_application_version(&QString::from(env!("CARGO_PKG_VERSION")));
        app.as_mut().set_application_display_name(&QString::from("PipeWire Effects"));
    }
    choose_style();

    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/org/pwfx/qml/Main.qml"));
    }
    if let Some(app) = app.as_mut() {
        std::process::exit(app.exec());
    }
}
