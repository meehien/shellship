#include "toolbar.h"

#include <QBoxLayout>
#include <QEvent>
#include <QKeyEvent>
#include <QLineEdit>
#include <QStyleOption>

#include "layout.h"
#include "look.h"
#include "window.h"

BarEnd *BarEnd::of(QToolBar *bar) {
    auto *end = bar->findChild<BarEnd *>(Qt::FindDirectChildrenOnly);
    return end ? end : new BarEnd(bar);
}

BarEnd::BarEnd(QToolBar *bar) : QWidget(bar), m_bar(bar) {
    m_row = new QBoxLayout(QBoxLayout::LeftToRight, this);
    m_row->setContentsMargins(0, 0, 0, 0);
    m_row->setSpacing(0);
    bar->installEventFilter(this);
    show();
}

void BarEnd::add(QWidget *w, bool first) {
    m_row->insertWidget(first ? 0 : -1, w, 0, Qt::AlignCenter);
    w->show();
    place();
}

// The toolbar's margin keeps the room for it.
void BarEnd::place() {
    const bool flat = m_bar->orientation() == Qt::Horizontal;
    m_row->setDirection(flat ? QBoxLayout::LeftToRight : QBoxLayout::TopToBottom);
    const QSize s = m_row->sizeHint();
    const QMargins in = m_bar->layout()->contentsMargins();
    m_bar->setContentsMargins(0, 0, flat ? s.width() : 0, flat ? 0 : s.height());
    m_bar->setMinimumSize(flat ? 0 : s.width() + in.left() + in.right(), flat ? s.height() + in.top() + in.bottom() : 0);
    // An open overflow makes the toolbar higher.
    const QSize one = m_bar->sizeHint().expandedTo(m_bar->minimumSize());
    setGeometry(flat ? QRect(m_bar->width() - in.right() - s.width(), 0, s.width(), qMin(m_bar->height(), one.height()))
                     : QRect(0, m_bar->height() - in.bottom() - s.height(), qMin(m_bar->width(), one.width()), s.height()));
    raise();
}

bool BarEnd::event(QEvent *e) {
    const bool done = QWidget::event(e);
    if (e->type() == QEvent::LayoutRequest)
        place();
    return done;
}

bool BarEnd::eventFilter(QObject *, QEvent *e) {
    if (e->type() == QEvent::Resize || e->type() == QEvent::StyleChange)
        place();
    return false;
}

// ---- the buttons --------------------------------------------------------------------------

void MenuButton::setOpens(bool opens) {
    m_opens = opens;
    setPopupMode(opens ? InstantPopup : DelayedPopup);
    updateGeometry();
}

void MenuButton::initStyleOption(QStyleOptionToolButton *option) const {
    QToolButton::initStyleOption(option);
    if (m_opens)
        option->features |= QStyleOptionToolButton::HasMenu;
}

Toolbar::Toolbar(QWidget *parent) : QToolBar(parent) {
    setObjectName(QStringLiteral("main-toolbar"));
    setMovable(false);
    setFloatable(false);
    // The menu of shellship-ui, in place of Qt's that only hides the bar.
    setContextMenuPolicy(Qt::CustomContextMenu);
    connect(this, &QWidget::customContextMenuRequested, this, [this](const QPoint &pos) {
        // The item under the pointer, if any: its widget has its place.
        QWidget *w = childAt(pos);
        while (w && w != this && !w->property("tbItem").isValid())
            w = w->parentWidget();
        bridge::user_bar_menu((w && w != this ? w->property("tbItem").toString() : QString()).toUtf8(), MainWindow::at(this, pos));
    });
}

void Toolbar::spring() {
    auto *w = new QWidget(this);
    w->setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Expanding);
    addWidget(w);
}

QWidget *Toolbar::make(const bridge::Tool &t) {
    const auto button = [&] {
        auto *b = new MenuButton(this);
        b->setAutoRaise(true);
        b->setFocusPolicy(Qt::NoFocus);
        b->setIconSize(iconSize());
        const QByteArray id = t.id.bytes();
        b->setOpens(t.opens);
        if (t.opens)
            connect(b, &QToolButton::pressed, this, [b, id] {
                MainWindow::the()->press(b, [&](bridge::At at) { bridge::user_tool(id, at); });
            });
        else
            connect(b, &QToolButton::clicked, this, [b, id] {
                // It has toggled itself: what it shows is said by shellship-ui.
                if (b->isCheckable())
                    b->toggle();
                bridge::user_tool(id, MainWindow::at(b, QPoint(0, b->height())));
            });
        addWidget(b);
        return b;
    };
    switch (t.kind) {
    case bridge::ToolKind::Button:
        return button();
    case bridge::ToolKind::Search: {
        // At the side there is only room for the icons.
        if (orientation() == Qt::Vertical)
            return button();
        auto *e = new Field(this, bridge::user_search_key);
        e->addAction(look::tool(t.icon), QLineEdit::LeadingPosition);
        e->setMinimumWidth(ui::chars(24));
        e->setMaximumWidth(ui::chars(55));
        e->setSizePolicy(QSizePolicy::Preferred, QSizePolicy::Fixed);
        connect(e, &QLineEdit::textEdited, this, [](const QString &text) { bridge::user_narrow(text.toUtf8()); });
        m_search = e;
        addWidget(e);
        return e;
    }
    case bridge::ToolKind::Separator:
        return widgetForAction(addSeparator());
    case bridge::ToolKind::Space: {
        auto *w = new QWidget(this);
        w->setFixedSize(14, 14);
        addWidget(w);
        return w;
    }
    case bridge::ToolKind::Flexible:
        spring();
        return widgetForAction(actions().last());
    }
    return nullptr;
}

void Toolbar::set(Part &part, const bridge::Tool &t, const bridge::Bars &b) {
    part.widget->setProperty("tbItem", QString(t.place));
    if (auto *e = qobject_cast<QLineEdit *>(part.widget)) {
        e->setPlaceholderText(t.label);
        e->setToolTip(t.tip);
        if (e->text() != QString(b.narrowed))
            e->setText(b.narrowed);
        return;
    }
    auto *w = qobject_cast<QToolButton *>(part.widget);
    if (!w)
        return;
    if (part.icon != QString(t.icon) || w->icon().isNull()) {
        part.icon = t.icon;
        w->setIcon(look::tool(part.icon));
    }
    w->setText(t.label);
    w->setToolTip(t.tip);
    w->setAccessibleName(t.label);
    w->setToolButtonStyle(!t.shown || orientation() == Qt::Vertical ? Qt::ToolButtonIconOnly
                          : !b.tools_pictures                      ? Qt::ToolButtonTextOnly
                          : b.tools_under                          ? Qt::ToolButtonTextUnderIcon
                                                                   : Qt::ToolButtonTextBesideIcon);
    w->setEnabled(t.enabled);
    w->setCheckable(t.switches);
    w->setChecked(t.switches && t.on);
}

void Toolbar::show(const bridge::Bars &b) {
    const bridge::List<bridge::Tool> zones[3] = {b.tools_start, b.tools_center, b.tools_end};
    QStringList now{QString::number(orientation())};
    for (const auto &zone : zones) {
        now << QStringLiteral("|");
        for (const bridge::Tool &t : zone)
            now << QString::number(int(t.kind)) + t.id;
    }
    if (now != m_made) {
        m_made = now;
        m_parts.clear();
        m_search = nullptr;
        clear();
        // Not the action to show the bar, which Qt keeps here.
        for (QAction *a : findChildren<QAction *>(Qt::FindDirectChildrenOnly))
            if (a != toggleViewAction())
                a->deleteLater();
        for (int z = 0; z < 3; ++z) {
            if ((z == 1 && zones[1].size) || z == 2)
                spring();
            for (const bridge::Tool &t : zones[z])
                m_parts.append({t.kind, t.id, t.icon, make(t)});
        }
        // What is in the middle stays there.
        if (zones[1].size && !zones[2].size)
            spring();
    }
    auto part = m_parts.begin();
    for (const auto &zone : zones)
        for (const bridge::Tool &t : zone)
            set(*part++, t, b);
    if (b.menu && !m_menu.widget) {
        auto *w = new MenuButton(this);
        w->setObjectName(QStringLiteral("menu-button"));
        w->setAutoRaise(true);
        w->setFocusPolicy(Qt::NoFocus);
        w->setIconSize(iconSize());
        w->setOpens(b.menu->opens);
        connect(w, &QToolButton::pressed, this, [this, w] {
            MainWindow::the()->press(w, [this](bridge::At at) { bridge::user_tool(m_menu.id.toUtf8(), at); });
        });
        BarEnd::of(this)->add(w, true);
        m_menu.widget = w;
    } else if (!b.menu && m_menu.widget) {
        m_menu.widget->hide();
        m_menu.widget->deleteLater();
        m_menu = {};
    }
    if (b.menu) {
        auto *w = static_cast<QToolButton *>(m_menu.widget);
        m_menu.id = b.menu->id;
        if (std::exchange(m_menu.icon, QString(b.menu->icon)) != QString(b.menu->icon))
            w->setIcon(look::tool(m_menu.icon));
        w->setToolTip(b.menu->tip);
        w->setAccessibleName(b.menu->label);
        w->setEnabled(b.menu->enabled);
    }
}

void Toolbar::redraw() {
    for (Part &p : m_parts)
        if (auto *b = qobject_cast<QToolButton *>(p.widget))
            b->setIcon(look::tool(p.icon));
    if (auto *b = qobject_cast<QToolButton *>(m_menu.widget))
        b->setIcon(look::tool(m_menu.icon));
}
