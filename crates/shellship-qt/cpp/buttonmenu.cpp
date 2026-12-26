#include "buttonmenu.h"

#include <QActionGroup>
#include <QApplication>
#include <QIcon>
#include <QKeyEvent>
#include <QMouseEvent>
#include <QPainter>

#include "layout.h"
#include "look.h"

namespace {
// The buttons of an entry, as shellship-ui names them.
constexpr const char *Buttons = "buttons";

// The name that ShellShipStyle has for it.
QString groupName(bridge::GroupStyle style) {
    switch (style) {
    case bridge::GroupStyle::Shaded:
        return QStringLiteral("shaded");
    case bridge::GroupStyle::Tree:
        return QStringLiteral("tree");
    case bridge::GroupStyle::Blocks:
        return QStringLiteral("blocks");
    }
    return {};
}

// The highlight of a button: 2px around its icon.
int box() { return ui::icon() + 2; }
}

QString ButtonMenu::withRoom(const QString &text, int buttons) const {
    // The menu keeps room at the right for keys, as wide as this text.
    const int blank = qMax(1, fontMetrics().horizontalAdvance(QLatin1Char(' ')));
    return text + QLatin1Char('\t') + QString(buttons * (box() + ui::unit() / 2) / blank + 1, QLatin1Char(' '));
}

ButtonMenu::ButtonMenu(uint64_t source, QWidget *parent) : QMenu(parent), m_source(source) {
    connect(this, &QMenu::aboutToShow, this, &ButtonMenu::fill);
}

ButtonMenu::~ButtonMenu() {
    giveUp();
    bridge::menu_gone({&m_source, 1});
}

void ButtonMenu::giveUp() {
    clear();
    for (ButtonMenu *m : findChildren<ButtonMenu *>(Qt::FindDirectChildrenOnly))
        m->deleteLater();
    bridge::menu_gone({m_kept.constData(), uintptr_t(m_kept.size())});
    m_kept.clear();
}

void ButtonMenu::fill() {
    giveUp();
    bridge::menu_items(m_source, this, [](void *to, const bridge::Item *item) { static_cast<ButtonMenu *>(to)->add(*item); });
}

void ButtonMenu::add(const bridge::Item &item) {
    QString label = item.label;
    label.replace(QLatin1Char('&'), QLatin1String("&&"));
    const auto entry = [&] {
        // At the right are its buttons, its keys or what more there is to say.
        const int own = int(item.buttons.size);
        const QString right = item.keys.empty() ? item.detail : item.keys;
        auto *a = new QAction(own ? withRoom(label, own) : right.isEmpty() ? label : label + QLatin1Char('\t') + right, this);
        a->setIcon(item.dot         ? look::dot(look::colour(item.dot))
                   : item.picture.size ? look::named(item.picture, look::colour(item.picture_colour))
                                    : look::action(item.id));
        a->setEnabled(item.enabled);
        if (own) {
            QList<Button> all;
            for (const bridge::ItemBtn &b : item.buttons) {
                all << Button{look::button(b.icon), b.tip, QKeySequence(QString(b.key)), b.always, b.closes, b.press};
                m_kept << b.press;
            }
            a->setProperty(Buttons, QVariant::fromValue(all));
        }
        if (item.on != bridge::Check::None) {
            a->setCheckable(true);
            if (item.radio) {
                // One group between two lines.
                QActionGroup *group = actions().isEmpty() ? nullptr : actions().last()->actionGroup();
                (group ? group : new QActionGroup(this))->addAction(a);
            }
            a->setChecked(item.on == bridge::Check::On);
        }
        addAction(a);
        return a;
    };
    QAction *a = nullptr;
    switch (item.kind) {
    case bridge::ItemKind::Do: {
        a = entry();
        const uint64_t what = item.what;
        m_kept << what;
        // After the menu has gone.
        connect(a, &QAction::triggered, this, [what] { bridge::menu_use(what); });
        break;
    }
    case bridge::ItemKind::Sub: {
        a = entry();
        a->setMenu(new ButtonMenu(item.what, this));
        break;
    }
    case bridge::ItemKind::Line:
        addSeparator();
        return;
    case bridge::ItemKind::Gap:
        // The style draws the groups apart.
        return;
    case bridge::ItemKind::Heading:
        if (!item.group) {
            addSection(label);
            return;
        }
        a = addAction(label);
        a->setEnabled(false);
        a->setProperty("heading", true);
        break;
    }
    if (item.group) {
        a->setProperty("group", groupName(item.group->style));
        a->setProperty("first", item.group->first);
        a->setProperty("last", item.group->last);
    }
}

QList<ButtonMenu::Button> ButtonMenu::buttons(const QAction *a) { return a ? a->property(Buttons).value<QList<Button>>() : QList<Button>(); }

// What lights up: 4px less at both ends.
QRect ButtonMenu::line(QAction *a) const { return actionGeometry(a).adjusted(4, 0, -4, 0); }

// The last one is at the end.
QRect ButtonMenu::place(QAction *a, qsizetype before) const {
    const QRect r = ui::atEnd(line(a), box(), int(before));
    return isRightToLeft() ? QRect(line(a).left() + line(a).right() - r.right(), r.top(), r.width(), r.height()) : r;
}

QList<QRect> ButtonMenu::places(QAction *a) const {
    QList<QRect> all{line(a)};
    for (qsizetype i = 0, n = buttons(a).size(); i < n; ++i)
        all << place(a, i);
    return all;
}

qsizetype ButtonMenu::at(const QPoint &pos) const {
    QAction *a = actionAt(pos);
    const qsizetype n = buttons(a).size();
    for (qsizetype i = 0; i < n; ++i)
        if (place(a, n - 1 - i).contains(pos))
            return i;
    return -1;
}

void ButtonMenu::paintEvent(QPaintEvent *event) {
    QMenu::paintEvent(event);
    QPainter p(this);
    const qsizetype on = at(mapFromGlobal(QCursor::pos()));
    for (QAction *a : actions()) {
        const bool active = a == activeAction();
        const QList<Button> all = buttons(a);
        for (qsizetype i = 0; i < all.size(); ++i) {
            if (!active && !all[i].always)
                continue;
            const QRect r = place(a, all.size() - 1 - i);
            if (active && i == on) {
                QColor c = palette().color(QPalette::HighlightedText);
                c.setAlphaF(0.25f);
                p.setPen(Qt::NoPen);
                p.setBrush(c);
                p.setRenderHint(QPainter::Antialiasing);
                p.drawRoundedRect(r, 3, 3);
            }
            all[i].icon.paint(&p, r.adjusted(2, 2, -2, -2), Qt::AlignCenter, active ? QIcon::Selected : QIcon::Normal);
        }
    }
}

void ButtonMenu::mouseMoveEvent(QMouseEvent *event) {
    QMenu::mouseMoveEvent(event);
    QAction *a = activeAction();
    if (a)
        update(actionGeometry(a));
    const qsizetype on = at(event->position().toPoint());
    setToolTip(on < 0 ? QString() : buttons(a)[on].tip);
}

void ButtonMenu::mousePressEvent(QMouseEvent *event) {
    if (at(event->position().toPoint()) < 0)
        QMenu::mousePressEvent(event);
}

void ButtonMenu::mouseReleaseEvent(QMouseEvent *event) {
    const QPoint pos = event->position().toPoint();
    if (const qsizetype on = at(pos); on >= 0)
        use(buttons(actionAt(pos))[on]);
    else
        QMenu::mouseReleaseEvent(event);
}

void ButtonMenu::keyPressEvent(QKeyEvent *event) {
    for (const Button &b : buttons(activeAction()))
        if (!b.key.isEmpty() && b.key == QKeySequence(event->keyCombination())) {
            use(b);
            return;
        }
    QMenu::keyPressEvent(event);
}

void ButtonMenu::use(const Button &b) {
    if (b.closes) {
        // All of them, from the last one on. The menu that is gone gives its numbers up later.
        const uint64_t press = b.press;
        while (auto *open = qobject_cast<QMenu *>(QApplication::activePopupWidget()))
            open->close();
        bridge::menu_use(press);
        return;
    }
    bridge::menu_use(b.press);
    // Later: this is called by one of the entries.
    QMetaObject::invokeMethod(this, &ButtonMenu::fill, Qt::QueuedConnection);
}
