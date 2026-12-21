#include "tray.h"
#include "app.h"

#include <KDBusService>
#include <KStatusNotifierItem>

#include <cmath>

#include <QtCore/QDir>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtDBus/QDBusConnection>
#include <QtDBus/QDBusConnectionInterface>
#include <QtDBus/QDBusInterface>
#include <QtGui/QFont>
#include <QtGui/QFontMetricsF>
#include <QtGui/QGuiApplication>
#include <QtGui/QPainter>
#include <QtGui/QPainterPath>
#include <QtGui/QPixmap>
#include <QtGui/QStyleHints>
#include <QtGui/QWindow>
#include <QtQml/QQmlApplicationEngine>
#include <QtQml/QQmlContext>
#include <QtWidgets/QApplication>
#include <QtWidgets/QMenu>
#include <QtWidgets/QSystemTrayIcon>

namespace {

TuxTray *g_tray = nullptr;

const QString kAppId = QStringLiteral("io.github.tuxmouse.TuxMouse");

QString toQString(rust::Str s)
{
    return QString::fromUtf8(s.data(), static_cast<qsizetype>(s.size()));
}

// ---- drawing --------------------------------------------------------------
// Geometry in unit coordinates (0..1 of the icon size): the penguin-mouse
// of the logo reduced to an outline: egg body, flippers, feet and the
// wheel-crest on the head. The belly (lower part) holds the number.

QPainterPath bodyPath(qreal s)
{
    auto p = [s](qreal x, qreal y) { return QPointF(x * s, y * s); };
    QPainterPath b;
    b.moveTo(p(0.5, 0.05));
    b.cubicTo(p(0.76, 0.05), p(0.91, 0.40), p(0.91, 0.63));
    b.cubicTo(p(0.91, 0.85), p(0.75, 0.93), p(0.5, 0.93));
    b.cubicTo(p(0.25, 0.93), p(0.09, 0.85), p(0.09, 0.63));
    b.cubicTo(p(0.09, 0.40), p(0.24, 0.05), p(0.5, 0.05));
    b.closeSubpath();
    return b;
}

QPainterPath flippersPath(qreal s)
{
    auto p = [s](qreal x, qreal y) { return QPointF(x * s, y * s); };
    QPainterPath f;
    // Left flipper: a small wing sticking out of the body's side.
    f.moveTo(p(0.12, 0.50));
    f.cubicTo(p(0.04, 0.56), p(-0.005, 0.68), p(0.02, 0.72));
    f.cubicTo(p(0.045, 0.75), p(0.09, 0.71), p(0.10, 0.68));
    f.closeSubpath();
    // Right flipper (mirrored).
    f.moveTo(p(0.88, 0.50));
    f.cubicTo(p(0.96, 0.56), p(1.005, 0.68), p(0.98, 0.72));
    f.cubicTo(p(0.955, 0.75), p(0.91, 0.71), p(0.90, 0.68));
    f.closeSubpath();
    return f;
}

QPainterPath feetPath(qreal s)
{
    QPainterPath f;
    f.addEllipse(QPointF(0.35 * s, 0.945 * s), 0.10 * s, 0.045 * s);
    f.addEllipse(QPointF(0.65 * s, 0.945 * s), 0.10 * s, 0.045 * s);
    return f;
}

QPainterPath boltPath(qreal s)
{
    auto p = [s](qreal x, qreal y) { return QPointF(x * s, y * s); };
    QPainterPath b;
    b.moveTo(p(0.555, 0.085));
    b.lineTo(p(0.415, 0.235));
    b.lineTo(p(0.495, 0.235));
    b.lineTo(p(0.445, 0.355));
    b.lineTo(p(0.595, 0.195));
    b.lineTo(p(0.515, 0.195));
    b.closeSubpath();
    return b;
}

QFont numberFont(qreal pixelSize)
{
    QFont f(QStringLiteral("Noto Sans"));
    f.setStyleHint(QFont::SansSerif);
    f.setStretch(QFont::Condensed);
    f.setWeight(QFont::Black);
    f.setPixelSize(qMax(1, qRound(pixelSize)));
    f.setHintingPreference(QFont::PreferNoHinting);
    return f;
}

// The belly text as a path, laid out at a large reference size: the number
// and a smaller "%" sharing its baseline. `digitHeight` receives the height
// of a digit (used to scale every text to the same visual size).
QPainterPath textPath(const QString &text, qreal *digitHeight)
{
    const qreal ref = 100.0;
    const QFont big = numberFont(ref);
    const QFont small = numberFont(ref * 0.62);
    QPainterPath zero;
    zero.addText(0, 0, big, QStringLiteral("0"));
    *digitHeight = zero.boundingRect().height();

    QPainterPath path;
    QString main = text;
    QString pct;
    if (main.endsWith(QLatin1Char('%'))) {
        main.chop(1);
        pct = QStringLiteral("%");
    }
    path.addText(0, 0, big, main);
    if (!pct.isEmpty()) {
        const qreal x = path.isEmpty() ? 0 : path.boundingRect().right() + ref * 0.04;
        QPainterPath p;
        p.addText(0, 0, small, pct);
        // Raise the % a little so its top lines up with the digits' top.
        const qreal dy = -(*digitHeight) + p.boundingRect().height();
        path.addPath(p.translated(x - p.boundingRect().left(), dy));
    }
    return path;
}

bool isDark(const QColor &c)
{
    // Relative luminance, good enough to tell dark from light text.
    return 0.2126 * c.redF() + 0.7152 * c.greenF() + 0.0722 * c.blueF() < 0.5;
}

QColor levelColor(int level, const QColor &fg)
{
    switch (level) {
    case 1:
        // Breeze "neutral" amber; a darker shade for dark glyphs (light
        // panels), where #f67400 has only 2.5:1 contrast.
        return isDark(fg) ? QColor(0xb3, 0x53, 0x00) : QColor(0xf6, 0x74, 0x00);
    case 2:
        return QColor(0xda, 0x44, 0x53); // Breeze "negative" red
    default:
        return fg;
    }
}

// The opposite-luminance colour of the halo drawn around the glyph.
QColor haloColor(const QColor &fg)
{
    return isDark(fg) ? QColor(0xfc, 0xfc, 0xfc) : QColor(0x23, 0x26, 0x29);
}

} // namespace

namespace {

// The glyph itself in `fg`, fully opaque, without the halo.
QImage paintGlyph(int size, const TrayGlyph &glyph, const QColor &fg)
{
    const qreal s = size;
    QImage img(size, size, QImage::Format_ARGB32_Premultiplied);
    img.fill(Qt::transparent);
    QPainter p(&img);
    p.setRenderHint(QPainter::Antialiasing);

    // Thin outline; never below one device pixel.
    // Thin outline: exactly one pixel on panel sizes, thicker when large.
    const qreal stroke = s <= 24 ? 1.0 : s / 19.0;
    const QPainterPath body = bodyPath(s);
    p.setPen(QPen(fg, stroke, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
    p.setBrush(Qt::NoBrush);
    p.drawPath(body);
    p.setPen(Qt::NoPen);
    p.setBrush(fg);
    p.drawPath(flippersPath(s));
    p.drawPath(feetPath(s));

    // Head: the wheel crest, or a lightning bolt while charging.
    if (glyph.charging) {
        // Small icons get a bigger bolt that may cross the head outline
        // (cut free around it), so it reads as a bolt, not a dot.
        QPainterPath bolt = boltPath(s);
        if (s < 40) {
            const QPointF c = bolt.boundingRect().center();
            QTransform t;
            t.translate(c.x(), c.y() - 0.03 * s);
            t.scale(1.45, 1.3);
            t.translate(-c.x(), -c.y());
            bolt = t.map(bolt);
            p.save();
            p.setCompositionMode(QPainter::CompositionMode_DestinationOut);
            p.setOpacity(1.0);
            p.setPen(QPen(Qt::black, 1.6, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
            p.setBrush(Qt::black);
            p.drawPath(bolt);
            p.restore();
            p.setPen(Qt::NoPen);
        }
        p.setBrush(QColor(0x27, 0xae, 0x60));
        p.drawPath(bolt);
    } else {
        const qreal w = qMax(1.6, 0.11 * s);
        p.drawRoundedRect(QRectF(0.5 * s - w / 2, 0.13 * s, w, 0.15 * s), w / 2, w / 2);
    }

    QString text = glyph.text;
    // At panel sizes the "%" is a smudge and takes the digits' width.
    if (size <= 24 && text.endsWith(QLatin1Char('%')))
        text.chop(1);
    if (!text.isEmpty()) {
        qreal digitH = 1;
        QPainterPath t = textPath(text, &digitH);
        const QRectF tb = t.boundingRect();
        // The belly: wide and as tall as possible below the head. Small
        // icons let the number run over the outline (cut free below) so it
        // stays readable; big ones keep it inside the body.
        const qreal k = qBound(0.0, (s - 24.0) / (64.0 - 24.0), 1.0);
        auto mix = [k](qreal small, qreal big) { return small + (big - small) * k; };
        const QRectF belly(mix(0.03, 0.135) * s, mix(0.33, 0.38) * s, mix(0.94, 0.73) * s,
                           mix(0.52, 0.44) * s);
        qreal scale = belly.height() / digitH;
        if (tb.width() * scale > belly.width())
            scale = belly.width() / tb.width();
        // Snap the digit height to whole pixels for crisper small sizes.
        const qreal snapped = std::floor(digitH * scale);
        if (snapped >= 4 && snapped < digitH * scale)
            scale = snapped / digitH;
        QTransform m;
        const qreal cx = belly.center().x() - (tb.left() + tb.width() / 2) * scale;
        // Digits sit on the belly's vertical centre (the baseline is y=0).
        const qreal cy = belly.center().y() + digitH * scale / 2;
        m.translate(qRound(cx * 2) / 2.0, qRound(cy));
        m.scale(scale, scale);
        const QPainterPath placed = m.map(t);
        // Cut the outline free around the digits.
        p.save();
        p.setOpacity(1.0);
        p.setCompositionMode(QPainter::CompositionMode_DestinationOut);
        p.setPen(QPen(Qt::black, qMax(1.0, s / 24.0) * 1.6, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        p.setBrush(Qt::black);
        p.drawPath(placed);
        p.restore();
        p.setPen(Qt::NoPen);
        p.setBrush(levelColor(glyph.level, fg));
        p.drawPath(placed);
    }
    p.end();
    return img;
}

} // namespace

QImage TuxTray::paint(int size, const TrayGlyph &glyph, const QColor &fg)
{
    // The panel colour is not known for sure (Breeze Twilight pairs light
    // application colours with a dark panel, and Plasma does not recolour
    // pixmap icons), so the glyph gets a halo of the opposite luminance:
    // invisible on a matching panel, an outline on a mismatched one. It also
    // fills the gaps cut around the digits and the bolt.
    const QImage glyphImg = paintGlyph(size, glyph, fg);
    QImage tinted = glyphImg;
    {
        QPainter t(&tinted);
        t.setCompositionMode(QPainter::CompositionMode_SourceIn);
        t.fillRect(tinted.rect(), haloColor(fg));
    }
    const int r = size <= 32 ? 1 : qRound(size / 32.0);
    QImage halo(size, size, QImage::Format_ARGB32_Premultiplied);
    halo.fill(Qt::transparent);
    {
        QPainter h(&halo);
        for (int dy = -r; dy <= r; ++dy)
            for (int dx = -r; dx <= r; ++dx)
                if (dx * dx + dy * dy <= r * r + r)
                    h.drawImage(dx, dy, tinted);
    }

    QImage img(size, size, QImage::Format_ARGB32_Premultiplied);
    img.fill(Qt::transparent);
    QPainter p(&img);
    p.setOpacity(glyph.dim == 1 ? 0.5 : glyph.dim == 2 ? 0.4 : 1.0);
    // Layer both first so the dim opacity applies once, not per layer.
    QImage both = halo;
    {
        QPainter b(&both);
        b.setOpacity(0.85);
        b.setCompositionMode(QPainter::CompositionMode_DestinationIn);
        b.fillRect(both.rect(), Qt::black);
        b.setOpacity(1.0);
        b.setCompositionMode(QPainter::CompositionMode_SourceOver);
        b.drawImage(0, 0, glyphImg);
    }
    p.drawImage(0, 0, both);
    p.end();
    return img;
}

QIcon TuxTray::icon(const TrayGlyph &glyph, const QColor &fg)
{
    QIcon icon;
    for (int size : {16, 22, 24, 32, 48, 64, 128})
        icon.addPixmap(QPixmap::fromImage(paint(size, glyph, fg)));
    return icon;
}

// ---- the tray item --------------------------------------------------------

TuxTray::TuxTray(bool enabled, QObject *parent)
    : QObject(parent)
    , m_platformPalette(QGuiApplication::palette())
{
    if (!enabled)
        return;
    m_sni = new KStatusNotifierItem(kAppId, this);
    m_sni->setCategory(KStatusNotifierItem::Hardware);
    m_sni->setStatus(KStatusNotifierItem::Active);
    m_sni->setTitle(QStringLiteral("TuxMouse"));
    m_sni->setToolTipTitle(QStringLiteral("TuxMouse"));
    // The built-in Quit calls qApp->quit() directly, which would skip the
    // unsaved-changes prompt and the worker shutdown.
    m_sni->setStandardActionsEnabled(false);

    m_menu = new QMenu();
    m_show = m_menu->addAction(QIcon::fromTheme(QStringLiteral("window")), QStringLiteral("Show TuxMouse"));
    connect(m_show, &QAction::triggered, this, [this] {
        if (m_windowShown)
            Q_EMIT hideRequested();
        else
            Q_EMIT showRequested();
    });
    m_info = m_menu->addAction(QStringLiteral("Not connected"));
    m_info->setEnabled(false);
    m_menu->addSeparator();
    m_autostartAction = m_menu->addAction(QStringLiteral("Start on login"));
    m_autostartAction->setCheckable(true);
    connect(m_autostartAction, &QAction::triggered, this, [this](bool on) { Q_EMIT autostartToggled(on); });
    m_menu->addSeparator();
    m_quit = m_menu->addAction(QIcon::fromTheme(QStringLiteral("application-exit")), QStringLiteral("Quit TuxMouse"));
    connect(m_quit, &QAction::triggered, this, [this] { Q_EMIT quitRequested(); });
    connect(m_menu, &QMenu::aboutToShow, this, [this] {
        // QAction checks itself when clicked; show the real state even if
        // the write was refused (QML refreshes it from the file next).
        m_autostartAction->setChecked(m_autostart);
        Q_EMIT menuAboutToShow();
    });
    m_sni->setContextMenu(m_menu);

    connect(m_sni, &KStatusNotifierItem::activateRequested, this, [this](bool, const QPoint &) {
        m_token = m_sni->providedToken();
        Q_EMIT activateRequested();
    });

    // Follow light/dark panel changes.
    qApp->installEventFilter(this);
    connect(QGuiApplication::styleHints(), &QStyleHints::colorSchemeChanged, this, [this] { rerender(); });

    m_glyph.text = QStringLiteral("–");
    m_glyph.dim = 2;
    rerender();
}

TuxTray::~TuxTray()
{
    if (g_tray == this)
        g_tray = nullptr;
    // m_menu belongs to the KStatusNotifierItem (setContextMenu).
}

void TuxTray::setWindowShown(bool shown)
{
    if (m_windowShown == shown)
        return;
    m_windowShown = shown;
    syncShowAction();
    Q_EMIT windowShownChanged();
}

void TuxTray::syncShowAction()
{
    if (m_show)
        m_show->setText(m_windowShown ? QStringLiteral("Hide TuxMouse") : QStringLiteral("Show TuxMouse"));
}

void TuxTray::setAutostart(bool on)
{
    if (m_autostartAction)
        m_autostartAction->setChecked(on);
    if (m_autostart == on)
        return;
    m_autostart = on;
    Q_EMIT autostartChanged();
}

bool TuxTray::hostAvailable() const
{
    if (!m_sni)
        return false;
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (bus.isConnected() && bus.interface()) {
        const QString watcher = QStringLiteral("org.kde.StatusNotifierWatcher");
        if (bus.interface()->isServiceRegistered(watcher)) {
            QDBusInterface w(watcher, QStringLiteral("/StatusNotifierWatcher"), watcher, bus);
            const QVariant v = w.property("IsStatusNotifierHostRegistered");
            if (v.isValid() && v.toBool())
                return true;
        }
    }
    // Legacy (XEmbed) system tray on X11.
    return QSystemTrayIcon::isSystemTrayAvailable();
}

void TuxTray::showMessage(const QString &title, const QString &text)
{
    if (m_sni)
        m_sni->showMessage(title, text, kAppId, 6000);
}

void TuxTray::raiseWindow(QWindow *window)
{
    if (!window)
        return;
    if (m_token.isEmpty())
        m_token = qEnvironmentVariable("XDG_ACTIVATION_TOKEN");
    const bool wayland = QGuiApplication::platformName().startsWith(QLatin1String("wayland"));
    if (!m_token.isEmpty() && wayland) {
        // Qt hands XDG_ACTIVATION_TOKEN to the compositor when it maps a
        // window; remap a visible but inactive window so it can be raised.
        if (window->isVisible() && !window->isActive())
            window->hide();
        qputenv("XDG_ACTIVATION_TOKEN", m_token.toUtf8());
    }
    m_token.clear();
    if (window->visibility() == QWindow::Minimized)
        window->showNormal();
    else
        window->show();
    window->raise();
    window->requestActivate();
}

void TuxTray::secondInstance()
{
    qInfo("tuxmouse: activated by a second launch");
    m_token = qEnvironmentVariable("XDG_ACTIVATION_TOKEN");
    Q_EMIT showRequested();
}

void TuxTray::update(const TrayGlyph &glyph, const QString &info, const QString &title,
                     const QString &subtitle)
{
    if (!m_sni)
        return;
    m_glyph = glyph;
    m_haveGlyph = true;
    m_info->setText(info);
    m_sni->setToolTipTitle(title);
    m_sni->setToolTipSubTitle(subtitle);
    rerender();
}

QColor TuxTray::panelTextColor() const
{
    // While TuxMouse forces its own Light/Dark scheme the application
    // palette no longer describes the desktop: use the platform's colour
    // scheme (or the palette seen before the override) instead.
    const bool overridden = !qApp->property("KDE_COLOR_SCHEME_PATH").toString().isEmpty();
    if (!overridden)
        return QGuiApplication::palette().color(QPalette::Active, QPalette::WindowText);
    switch (QGuiApplication::styleHints()->colorScheme()) {
    case Qt::ColorScheme::Dark:
        return QColor(0xfc, 0xfc, 0xfc);
    case Qt::ColorScheme::Light:
        return QColor(0x23, 0x26, 0x29);
    default:
        return m_platformPalette.color(QPalette::Active, QPalette::WindowText);
    }
}

void TuxTray::rerender()
{
    if (!m_sni)
        return;
    const QColor fg = panelTextColor();
    if (m_rendered && fg == m_renderedFg && m_glyph == m_renderedGlyph)
        return;
    m_rendered = true;
    m_renderedFg = fg;
    m_renderedGlyph = m_glyph;
    m_sni->setIconByPixmap(icon(m_glyph, fg));
}

bool TuxTray::eventFilter(QObject *watched, QEvent *event)
{
    if (watched == qApp && event->type() == QEvent::ApplicationPaletteChange) {
        if (qApp->property("KDE_COLOR_SCHEME_PATH").toString().isEmpty())
            m_platformPalette = QGuiApplication::palette();
        rerender();
    }
    return QObject::eventFilter(watched, event);
}

// ---- entry points ---------------------------------------------------------

void tuxmouse_install_tray(QQmlApplicationEngine &engine, bool tray, bool singleInstance)
{
    if (singleInstance) {
        // A second launch activates this instance and exits (two processes
        // would fight over the HID device).
        auto *service = new KDBusService(KDBusService::Unique | KDBusService::NoExitOnFailure, qApp);
        QObject::connect(service, &KDBusService::activateRequested, qApp, [](const QStringList &, const QString &) {
            if (g_tray)
                g_tray->secondInstance();
        });
    }
    g_tray = new TuxTray(tray, &engine);
    engine.rootContext()->setContextProperty(QStringLiteral("tray"), g_tray);
}

void tuxmouse_tray_update(rust::Str text, int32_t level, bool charging, int32_t dim, rust::Str info,
                          rust::Str title, rust::Str subtitle)
{
    if (!g_tray)
        return;
    TrayGlyph g;
    g.text = toQString(text);
    g.level = level;
    g.charging = charging;
    g.dim = dim;
    g_tray->update(g, toQString(info), toQString(title), toQString(subtitle));
}

bool tuxmouse_render_tray_icons(rust::Str dir, rust::Str specs_json)
{
    // Development aid: never needs a display.
    qputenv("QT_QPA_PLATFORM", "offscreen");
    static int argc = 1;
    static char arg0[] = "tuxmouse";
    static char *argv[] = {arg0, nullptr};
    QGuiApplication app(argc, argv);

    const QString out = toQString(dir);
    QDir().mkpath(out);
    const QJsonArray specs = QJsonDocument::fromJson(toQString(specs_json).toUtf8()).array();
    struct Bg {
        const char *name;
        QColor bg, fg;
    };
    // The last two are mismatched (the glyph follows the application
    // colours, the panel does not): Breeze Twilight's dark panel with light
    // app colours, and the reverse.
    const Bg bgs[] = {{"light", QColor(0xef, 0xf0, 0xf1), QColor(0x23, 0x26, 0x29)},
                      {"dark", QColor(0x20, 0x23, 0x26), QColor(0xfc, 0xfc, 0xfc)},
                      {"twilight", QColor(0x31, 0x36, 0x3b), QColor(0x23, 0x26, 0x29)},
                      {"reverse", QColor(0xef, 0xf0, 0xf1), QColor(0xfc, 0xfc, 0xfc)}};
    const int nBgs = static_cast<int>(sizeof(bgs) / sizeof(bgs[0]));
    const int sizes[] = {22, 32, 64};
    const int sheetSizes[] = {16, 22, 32, 64};

    // Contact sheet: one row per state; per background the native sizes and
    // the 22 px icon magnified 4x (nearest neighbour).
    const int labelW = 120, cellH = 100, zoom = 4;
    const int bandW = 16 + 22 + 32 + 64 + 22 * zoom + 6 * 12;
    QImage sheet(labelW + nBgs * bandW, cellH * static_cast<int>(specs.size()) + 30, QImage::Format_ARGB32);
    sheet.fill(Qt::white);
    QPainter sp(&sheet);
    sp.setFont(QFont(QStringLiteral("Noto Sans"), 9));
    sp.setPen(Qt::black);
    const char *heads[] = {"light panel", "dark panel", "Twilight (dark panel, light apps)",
                           "light panel, dark apps"};
    for (int b = 0; b < nBgs; ++b)
        sp.drawText(QRect(labelW + b * bandW, 0, bandW, 28), Qt::AlignCenter | Qt::TextWordWrap,
                    QStringLiteral("%1\n16 / 22 / 32 / 64 / 22 at 4x").arg(QLatin1String(heads[b])));

    bool ok = true;
    int row = 0;
    for (const QJsonValue &v : specs) {
        const QJsonObject o = v.toObject();
        TrayGlyph g;
        g.text = o.value(QStringLiteral("text")).toString();
        g.level = o.value(QStringLiteral("level")).toInt();
        g.charging = o.value(QStringLiteral("charging")).toBool();
        g.dim = o.value(QStringLiteral("dim")).toInt();
        const QString name = o.value(QStringLiteral("name")).toString();
        const int y0 = 30 + row * cellH;
        sp.setPen(Qt::black);
        sp.drawText(QRect(6, y0, labelW - 8, cellH), Qt::AlignVCenter | Qt::AlignLeft, name);
        for (int b = 0; b < nBgs; ++b) {
            const Bg &bg = bgs[b];
            for (int size : sizes) {
                QImage img(size, size, QImage::Format_ARGB32);
                img.fill(bg.bg);
                QPainter p(&img);
                p.drawImage(0, 0, TuxTray::paint(size, g, bg.fg));
                p.end();
                const QString file = QStringLiteral("%1/tray_%2_%3_%4.png").arg(out, name).arg(size).arg(QLatin1String(bg.name));
                ok = img.save(file) && ok;
            }
            const int x0 = labelW + b * bandW;
            sp.fillRect(QRect(x0 + 2, y0 + 2, bandW - 4, cellH - 4), bg.bg);
            int x = x0 + 12;
            for (int size : sheetSizes) {
                sp.drawImage(x, y0 + (cellH - size) / 2, TuxTray::paint(size, g, bg.fg));
                x += size + 12;
            }
            const QImage z = TuxTray::paint(22, g, bg.fg).scaled(22 * zoom, 22 * zoom, Qt::KeepAspectRatio, Qt::FastTransformation);
            sp.drawImage(x, y0 + (cellH - z.height()) / 2, z);
        }
        ++row;
    }
    sp.end();
    ok = sheet.save(out + QStringLiteral("/tray_sheet.png")) && ok;
    return ok;
}
