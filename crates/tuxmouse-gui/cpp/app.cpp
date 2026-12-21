#include "app.h"
#include "tray.h"

#include <QtCore/QDir>
#include <QtCore/QSocketNotifier>
#include <QtCore/QFileInfo>
#include <QtCore/QLibraryInfo>
#include <QtCore/QTime>
#include <QtCore/QUrl>
#include <QtGui/QClipboard>
#include <QtGui/QGuiApplication>
#include <QtGui/QIcon>
#include <QtGui/QImage>
#include <QtGui/QPalette>
#include <QtQml/QQmlApplicationEngine>
#include <QtQml/QQmlComponent>
#include <QtQml/QQmlContext>
#include <QtQuick/QQuickWindow>
#include <QtQuickControls2/QQuickStyle>
#include <QtWidgets/QApplication>

#include <cerrno>
#include <csignal>
#include <fcntl.h>
#include <unistd.h>

namespace {

// SIGTERM (logout, `kill`), SIGINT and SIGHUP quit through the event loop,
// so aboutToQuit stops the device worker and main() waits for it instead of
// the process dying mid-transaction. Self-pipe: the handler only writes a
// byte; a QSocketNotifier picks it up on the GUI thread. No unsaved-changes
// prompt: nobody is there to answer it.
int g_signalPipe[2] = {-1, -1};

extern "C" void onQuitSignal(int)
{
    const int saved = errno;
    const char c = 1;
    [[maybe_unused]] const auto n = ::write(g_signalPipe[1], &c, 1);
    errno = saved;
}

void installQuitSignals(QCoreApplication &app)
{
    if (::pipe2(g_signalPipe, O_CLOEXEC | O_NONBLOCK) != 0) {
        qWarning("tuxmouse: no signal pipe; SIGTERM ends the process directly");
        return;
    }
    auto *notifier = new QSocketNotifier(g_signalPipe[0], QSocketNotifier::Read, &app);
    QObject::connect(notifier, &QSocketNotifier::activated, &app, [] {
        char buf[16];
        while (::read(g_signalPipe[0], buf, sizeof buf) > 0) {
        }
        qInfo("tuxmouse: quit signal received");
        // exit(), not quit(): quit() first closes the windows, and the
        // main window refuses that while it hides to the tray. exec()
        // still emits aboutToQuit on the way out.
        QCoreApplication::exit(0);
    });
    struct sigaction sa = {};
    sa.sa_handler = onQuitSignal;
    sigemptyset(&sa.sa_mask);
    sa.sa_flags = SA_RESTART;
    for (int sig : {SIGTERM, SIGINT, SIGHUP})
        ::sigaction(sig, &sa, nullptr);
}

QString toQString(rust::Str s)
{
    return QString::fromUtf8(s.data(), static_cast<qsizetype>(s.size()));
}

rust::String toRust(const QString &s)
{
    const QByteArray b = s.toUtf8();
    return rust::String(b.constData(), static_cast<size_t>(b.size()));
}

// org.kde.desktop when KDE's style is installed, Fusion otherwise. An
// explicit QT_QUICK_CONTROLS_STYLE always wins.
void pickStyle()
{
    if (!qEnvironmentVariableIsEmpty("QT_QUICK_CONTROLS_STYLE"))
        return;
    QStringList dirs = QString::fromLocal8Bit(qgetenv("QML_IMPORT_PATH"))
                           .split(QDir::listSeparator(), Qt::SkipEmptyParts);
    dirs += QString::fromLocal8Bit(qgetenv("QML2_IMPORT_PATH"))
                .split(QDir::listSeparator(), Qt::SkipEmptyParts);
    dirs << QLibraryInfo::path(QLibraryInfo::QmlImportsPath);
    for (const QString &d : dirs) {
        if (QFileInfo::exists(d + QStringLiteral("/org/kde/desktop/qmldir"))) {
            QQuickStyle::setStyle(QStringLiteral("org.kde.desktop"));
            return;
        }
    }
    QQuickStyle::setStyle(QStringLiteral("Fusion"));
}

// Kirigami Addons calls KDE's i18n functions (i18n, i18nc, i18nd, ...);
// they come from a context object. TuxMouse itself is not translated, so a
// pass-through that only substitutes %1, %2, ... keeps the UI in one
// language and needs no KI18n.
void installI18n(QQmlApplicationEngine &engine)
{
    QObject *ctx = nullptr;
    {
        QQmlComponent plain(&engine);
        plain.setData(R"(
import QtQml
QtObject {
    function fmt(s, args) {
        let out = String(s);
        for (let i = 0; i < args.length; ++i)
            if (args[i] !== undefined)
                out = out.split("%" + (i + 1)).join(String(args[i]));
        return out;
    }
    function i18n(s, a, b, c, d, e) { return fmt(s, [a, b, c, d, e]); }
    function i18nc(ctx, s, a, b, c, d, e) { return fmt(s, [a, b, c, d, e]); }
    function i18np(s, p, n, a, b, c) { return fmt(n === 1 ? s : p, [n, a, b, c]); }
    function i18ncp(ctx, s, p, n, a, b, c) { return fmt(n === 1 ? s : p, [n, a, b, c]); }
    function i18nd(dom, s, a, b, c, d, e) { return fmt(s, [a, b, c, d, e]); }
    function i18ndc(dom, ctx, s, a, b, c, d, e) { return fmt(s, [a, b, c, d, e]); }
    function i18ndp(dom, s, p, n, a, b, c) { return fmt(n === 1 ? s : p, [n, a, b, c]); }
    function i18ndcp(dom, ctx, s, p, n, a, b, c) { return fmt(n === 1 ? s : p, [n, a, b, c]); }
}
)", QUrl());
        ctx = plain.create();
    }
    if (ctx) {
        ctx->setParent(&engine);
        engine.rootContext()->setContextObject(ctx);
    }
}

} // namespace

int tuxmouse_run_app(bool tray, bool single_instance)
{
    static int argc = 1;
    static char arg0[] = "tuxmouse";
    static char *argv[] = {arg0, nullptr};

    QApplication::setDesktopFileName(QStringLiteral("io.github.tuxmouse.TuxMouse"));
    QApplication app(argc, argv);
    installQuitSignals(app);
    QApplication::setApplicationName(QStringLiteral("tuxmouse"));
    QApplication::setApplicationDisplayName(QStringLiteral("TuxMouse"));
    QApplication::setOrganizationDomain(QStringLiteral("tuxmouse.github.io"));
    QApplication::setWindowIcon(QIcon(QStringLiteral(":/tuxmouse/icons/io.github.tuxmouse.TuxMouse.svg")));
    // Without a platform theme (offscreen, plain X11) no icon theme is set.
    if (QIcon::themeName().isEmpty() || QIcon::themeName() == QStringLiteral("hicolor"))
        QIcon::setThemeName(QStringLiteral("breeze"));
    QIcon::setFallbackThemeName(QStringLiteral("hicolor"));
    pickStyle();
    // Closing the window may only hide it (tray); QML quits explicitly.
    QApplication::setQuitOnLastWindowClosed(false);

    QQmlApplicationEngine engine;
    installI18n(engine);
    tuxmouse_install_tray(engine, tray, single_instance);
    QObject::connect(&engine, &QQmlApplicationEngine::objectCreationFailed, &app,
                     [] { QCoreApplication::exit(1); }, Qt::QueuedConnection);
    engine.loadFromModule("io.github.tuxmouse", "Main");
    if (engine.rootObjects().isEmpty())
        return 1;
    return app.exec();
}

void tuxmouse_apply_scheme(rust::Str scheme_path, rust::Slice<const uint32_t> entries)
{
    const QString path = toQString(scheme_path);
    qApp->setProperty("KDE_COLOR_SCHEME_PATH", path);
    if (path.isEmpty() || entries.size() < 3) {
        // Back to the platform palette.
        QGuiApplication::setPalette(QPalette());
        return;
    }
    QPalette pal;
    for (size_t i = 0; i + 2 < entries.size(); i += 3) {
        const auto group = static_cast<QPalette::ColorGroup>(entries[i]);
        const auto role = static_cast<QPalette::ColorRole>(entries[i + 1]);
        pal.setColor(group, role, QColor::fromRgb(entries[i + 2]));
    }
    QGuiApplication::setPalette(pal);
}

void tuxmouse_set_clipboard(rust::Str text)
{
    if (QClipboard *c = QGuiApplication::clipboard())
        c->setText(toQString(text));
}

bool tuxmouse_grab_window(rust::Str path)
{
    const auto windows = QGuiApplication::topLevelWindows();
    for (QWindow *w : windows) {
        auto *qw = qobject_cast<QQuickWindow *>(w);
        if (!qw || !qw->isVisible())
            continue;
        const QImage img = qw->grabWindow();
        return !img.isNull() && img.save(toQString(path));
    }
    return false;
}

rust::String tuxmouse_local_file(rust::Str url)
{
    const QString s = toQString(url);
    const QUrl u(s);
    if (u.isLocalFile())
        return toRust(u.toLocalFile());
    if (u.scheme().isEmpty())
        return toRust(s);
    return rust::String();
}

rust::String tuxmouse_time_hms()
{
    return toRust(QTime::currentTime().toString(QStringLiteral("HH:mm:ss")));
}

rust::String tuxmouse_toolkit_version()
{
    return toRust(QStringLiteral("Qt %1 (built with %2), style %3")
                      .arg(QString::fromLatin1(qVersion()), QStringLiteral(QT_VERSION_STR),
                           QQuickStyle::name()));
}

rust::String tuxmouse_quick_style()
{
    return toRust(QQuickStyle::name());
}
