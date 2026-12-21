// System-tray icon (KStatusNotifierItem) with the battery drawn into the
// penguin-mouse outline, its context menu, and the single-instance hook.
//
// The QML side sees one object, the `tray` context property: it binds the
// window state into it and reacts to its signals (show/hide, quit, start on
// login). What the icon shows (text, colour class, tooltip) is computed in
// Rust (`src/tray.rs`) and pushed with `tuxmouse_tray_update`.
#pragma once

#include <QtCore/QObject>
#include <QtCore/QPointer>
#include <QtCore/QString>
#include <QtGui/QColor>
#include <QtGui/QIcon>
#include <QtGui/QImage>
#include <QtGui/QPalette>

class KStatusNotifierItem;
class QAction;
class QQmlApplicationEngine;
class QMenu;
class QWindow;

// What the icon shows. `level`/`dim` match `Level`/`Dim` in src/tray.rs.
struct TrayGlyph {
    QString text;
    int level = 0;   // 0 normal, 1 low (amber), 2 critical (red)
    bool charging = false;
    int dim = 0;     // 0 none, 1 asleep (50 %), 2 disconnected (40 %)
    bool operator==(const TrayGlyph &o) const
    {
        return text == o.text && level == o.level && charging == o.charging && dim == o.dim;
    }
};

class TuxTray : public QObject
{
    Q_OBJECT
    // A status notifier item exists (false in development modes).
    Q_PROPERTY(bool enabled READ enabled CONSTANT)
    Q_PROPERTY(bool windowShown READ windowShown WRITE setWindowShown NOTIFY windowShownChanged)
    Q_PROPERTY(bool autostart READ autostart WRITE setAutostart NOTIFY autostartChanged)

public:
    explicit TuxTray(bool enabled, QObject *parent = nullptr);
    ~TuxTray() override;

    bool enabled() const { return m_sni != nullptr; }
    bool windowShown() const { return m_windowShown; }
    void setWindowShown(bool shown);
    bool autostart() const { return m_autostart; }
    void setAutostart(bool on);

    // Whether a tray host shows the item right now (SNI watcher with a host,
    // or a legacy X11 system tray). Checked live.
    Q_INVOKABLE bool hostAvailable() const;
    // A passive message from the tray item (used once, on the first close).
    Q_INVOKABLE void showMessage(const QString &title, const QString &text);
    // Shows, raises and activates `window`, using the XDG activation token
    // from the tray click / second launch on Wayland.
    Q_INVOKABLE void raiseWindow(QWindow *window);

    void update(const TrayGlyph &glyph, const QString &info, const QString &title,
                const QString &subtitle);
    // Called by KDBusService when a second instance is launched.
    void secondInstance();

    // Paints the icon at `size` x `size` device pixels.
    static QImage paint(int size, const TrayGlyph &glyph, const QColor &fg);
    static QIcon icon(const TrayGlyph &glyph, const QColor &fg);

Q_SIGNALS:
    void windowShownChanged();
    void autostartChanged();
    // Left click on the icon.
    void activateRequested();
    // "Show TuxMouse" / a second launch.
    void showRequested();
    // "Hide TuxMouse".
    void hideRequested();
    void autostartToggled(bool on);
    void quitRequested();
    // The context menu is about to open (refresh the autostart state).
    void menuAboutToShow();

protected:
    bool eventFilter(QObject *watched, QEvent *event) override;

private:
    QColor panelTextColor() const;
    void rerender();
    void syncShowAction();

    KStatusNotifierItem *m_sni = nullptr;
    QMenu *m_menu = nullptr;
    QAction *m_show = nullptr;
    QAction *m_info = nullptr;
    QAction *m_autostartAction = nullptr;
    QAction *m_quit = nullptr;
    bool m_windowShown = false;
    bool m_autostart = false;
    TrayGlyph m_glyph;
    bool m_haveGlyph = false;
    QColor m_renderedFg;
    TrayGlyph m_renderedGlyph;
    bool m_rendered = false;
    QPalette m_platformPalette;
    QString m_token;
};

// Creates the tray object (exposed to QML as `tray`; without `tray` it
// exists but shows nothing) and, with `singleInstance`, the KDBusService
// that makes a second launch activate this instance instead.
void tuxmouse_install_tray(QQmlApplicationEngine &engine, bool tray, bool singleInstance);
