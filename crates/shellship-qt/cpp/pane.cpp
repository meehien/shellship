#include "pane.h"

#include <QApplication>
#include <QBoxLayout>
#include <QDrag>
#include <QHeaderView>
#include <QLabel>
#include <QLineEdit>
#include <QListView>
#include <QMimeData>
#include <QMouseEvent>
#include <QPainter>
#include <QPushButton>
#include <QRubberBand>
#include <QScrollBar>
#include <QSplitter>
#include <QStackedWidget>
#include <QTabBar>
#include <QToolButton>
#include <QTreeView>
#include <QUrl>

#include "extract.h"
#include "layout.h"
#include "look.h"
#include "rows.h"
#include "style.h"
#include "texts.h"
#include "window.h"

namespace {

enum Page { ListPage, LoadingPage, MessagePage };

// A line of text that ends with … if there is no room for all of it.
class Line : public QLabel {
    using QLabel::QLabel;
    void paintEvent(QPaintEvent *) override {
        QPainter p(this);
        const QRect room = contentsRect();
        style()->drawItemText(&p, room, Qt::AlignLeft | Qt::AlignVCenter, palette(), isEnabled(), fontMetrics().elidedText(text(), Qt::ElideRight, room.width()), foregroundRole());
    }
};

// Says when its tabs have other places, and marks where one that is dragged lands.
class Tabs : public QTabBar {
public:
    Tabs(QWidget *parent, std::function<void()> moved) : QTabBar(parent), m_moved(std::move(moved)) {}
    // Before this one, or after the last one; below 0: nowhere.
    void mark(int before) {
        if (std::exchange(m_mark, before) != before)
            update();
    }

protected:
    void tabLayoutChange() override { m_moved(); }
    void paintEvent(QPaintEvent *event) override {
        QTabBar::paintEvent(event);
        if (m_mark < 0 || !count())
            return;
        const QRect near = tabRect(qMin(m_mark, count() - 1));
        const int x = m_mark < count() ? near.left() : near.right() + 1;
        QPainter(this).fillRect(QRect(qBound(0, x - 1, width() - 3), near.top(), 3, near.height()), palette().color(QPalette::Highlight));
    }

private:
    std::function<void()> m_moved;
    int m_mark = -1;
};

// The sign of a tab that is pinned.
QPixmap pin(const QColor &colour, qreal ratio) {
    QPixmap pm(QSize(14, 14) * ratio);
    pm.setDevicePixelRatio(ratio);
    pm.fill(Qt::transparent);
    QPainter p(&pm);
    p.setRenderHint(QPainter::Antialiasing);
    p.scale(14 / 16.0, 14 / 16.0);
    const QColor c = colour.isValid() ? colour : QColor(0x8a, 0x8a, 0x8a);
    for (const QRectF &r : {QRectF(4, 1.5, 8, 2), QRectF(5.5, 3.5, 5, 4.5), QRectF(3, 8, 10, 2), QRectF(7.4, 10, 1.2, 5)})
        p.fillRect(r, c);
    return pm;
}

QStringList files(const QMimeData *data) {
    QStringList all;
    for (const QUrl &u : data->urls())
        if (u.isLocalFile())
            all << u.toLocalFile();
    return all;
}

const QString TabMime = QStringLiteral("application/x-shellship-tab");

// What is on its way: a tab of a pane, or its files, taken at a place of their list.
struct {
    const Pane *from;
    int tab;
    QPoint at;
} dragged{nullptr, -1, {}};

} // namespace

Pane::Pane(int side, QWidget *parent) : QWidget(parent), m_side(side) {
    setAcceptDrops(true);
    auto *layout = new QVBoxLayout(this);
    layout->setContentsMargins(0, 0, 0, 0);
    layout->setSpacing(0);
    makeTabs();
    makePath();
    makeViews();
    m_statusBar = new QWidget(this);
    m_statusBar->installEventFilter(this);
    m_statusBar->setContextMenuPolicy(Qt::CustomContextMenu);
    connect(m_statusBar, &QWidget::customContextMenuRequested, this, [this](const QPoint &pos) { bridge::user_status_menu(MainWindow::at(m_statusBar, pos)); });
    auto *line = new QHBoxLayout(m_statusBar);
    line->setContentsMargins(ui::unit(), 0, ui::unit(), 0);
    // As high with the transfers as without them.
    m_statusBar->setFixedHeight(qMax(fontMetrics().height(), 16) + ui::unit());
    line->setSpacing(ui::unit());
    m_status = new Line(m_statusBar);
    m_status->setTextFormat(Qt::PlainText);
    m_status->setForegroundRole(QPalette::PlaceholderText);
    // It gives way to what is at the right.
    m_status->setSizePolicy(QSizePolicy::Ignored, QSizePolicy::Preferred);
    line->addWidget(m_status, 1);
    layout->addWidget(m_statusBar);
    m_drop = new QRubberBand(QRubberBand::Rectangle, this);
}

// ---- the tabs -----------------------------------------------------------------------------

void Pane::makeTabs() {
    auto *row = new QWidget(this);
    auto *in = new QHBoxLayout(row);
    in->setSpacing(ui::unit() / 3);
    m_tabs = new Tabs(row, [this] { placeAdd(); });
    m_tabs->setDocumentMode(true);
    m_tabs->setTabsClosable(true);
    m_tabs->setMovable(true);
    m_tabs->setElideMode(Qt::ElideMiddle);
    m_tabs->setUsesScrollButtons(true);
    m_tabs->setProperty("used", false);
    m_tabs->installEventFilter(this);
    in->addWidget(m_tabs, 1);
    m_add = new QToolButton(row);
    m_add->setObjectName(QStringLiteral("new-tab"));
    m_add->setIcon(QIcon::fromTheme(QStringLiteral("list-add")));
    m_add->setToolTip(word::NEW_TAB);
    m_add->setAutoRaise(true);
    connect(m_add, &QToolButton::pressed, this, [this] {
        MainWindow::the()->press(m_add, [this](bridge::At at) { bridge::user_tab_add(m_side, at); });
    });
    layout()->addWidget(row);
    row->installEventFilter(this);

    connect(m_tabs, &QTabBar::currentChanged, this, [this](int i) {
        if (!m_setting && i >= 0)
            bridge::user_tab(m_side, i);
    });
    connect(m_tabs, &QTabBar::tabCloseRequested, this, [this](int i) { bridge::user_tab_close(m_side, i); });
    connect(m_tabs, &QTabBar::tabMoved, this, [this](int from, int to) {
        if (!m_setting)
            bridge::user_tab_moved(m_side, from, to);
    });
    connect(m_tabs, &QTabBar::tabBarDoubleClicked, this, [this](int i) {
        if (i < 0)
            bridge::user_tabs_twice(m_side, MainWindow::at(m_tabs, m_tabs->mapFromGlobal(QCursor::pos())));
    });
    m_tabs->setContextMenuPolicy(Qt::CustomContextMenu);
    connect(m_tabs, &QWidget::customContextMenuRequested, this, [this](const QPoint &pos) {
        if (const int i = m_tabs->tabAt(pos); i >= 0)
            bridge::user_tab_menu(m_side, i, MainWindow::at(m_tabs, pos));
    });
}

QWidget *Pane::closeButton(int tab) const {
    return m_tabs->tabButton(tab, QTabBar::ButtonPosition(m_tabs->style()->styleHint(QStyle::SH_TabBar_CloseButtonPosition, nullptr, m_tabs)));
}

QRect Pane::tabShape(int tab) const { return ShellShipStyle::tabShape(m_tabs, tab); }

void Pane::showTabs(const bridge::List<bridge::Tab> &tabs) {
    const bool before = std::exchange(m_setting, true);
    const int count = int(tabs.size);
    while (m_tabs->count() > count) {
        const int last = m_tabs->count() - 1;
        delete m_tabs->tabData(last).value<QObject *>();
        m_tabs->removeTab(last);
    }
    while (m_tabs->count() < count)
        // The style reads the colour of a tab from it.
        m_tabs->setTabData(m_tabs->addTab(QString()), QVariant::fromValue(new QObject(m_tabs)));
    const auto close = QTabBar::ButtonPosition(m_tabs->style()->styleHint(QStyle::SH_TabBar_CloseButtonPosition, nullptr, m_tabs));
    // The pin is on the side without the button that closes the tab.
    const auto other = close == QTabBar::LeftSide ? QTabBar::RightSide : QTabBar::LeftSide;
    for (int i = 0; i < count; ++i) {
        const bridge::Tab &t = tabs[i];
        const QString title = QString(t.title).replace(QLatin1Char('&'), QLatin1String("&&"));
        if (m_tabs->tabText(i) != title)
            m_tabs->setTabText(i, title);
        m_tabs->setTabToolTip(i, t.tip);
        QObject *data = m_tabs->tabData(i).value<QObject *>();
        const QColor colour = look::colour(t.colour);
        const QString drawn = t.icon + (t.pinned ? QStringLiteral("|") : QString()) + (t.off ? QStringLiteral("-") : QString()) + colour.name();
        if (data->property("drawn").toString() != drawn) {
            data->setProperty("drawn", drawn);
            data->setProperty("colour", colour);
            const QIcon icon = look::named(t.icon, colour);
            const int size = m_tabs->iconSize().width();
            m_tabs->setTabIcon(i, t.off ? QIcon(icon.pixmap(QSize(size, size), devicePixelRatioF(), QIcon::Disabled)) : icon);
            QWidget *old = m_tabs->tabButton(i, other);
            QLabel *sign = nullptr;
            if (t.pinned) {
                sign = new QLabel(m_tabs);
                sign->setPixmap(pin(colour, devicePixelRatioF()));
            }
            if (old || sign)
                m_tabs->setTabButton(i, other, sign);
            delete old;
        }
        m_tabs->setTabTextColor(i, t.off ? palette().color(QPalette::Disabled, QPalette::WindowText) : QColor());
        if (QWidget *button = closeButton(i))
            button->setVisible(t.closes);
        if (t.on)
            m_tabs->setCurrentIndex(i);
    }
    m_setting = before;
}

void Pane::placeAdd() {
    if (!m_add)
        return;
    QWidget *row = m_add->parentWidget();
    const int gap = ui::unit() / 3, last = m_tabs->count() - 1;
    const QSize size = m_add->sizeHint();
    // Its place at the end of the row is kept free of tabs.
    const QMargins room(gap, gap, 2 * gap + size.width(), 0);
    if (row->layout()->contentsMargins() != room)
        row->layout()->setContentsMargins(room);
    row->setMinimumHeight(size.height() + gap);
    const int tabs = last < 0 ? -1 : m_tabs->x() + m_tabs->tabRect(last).right() + 1;
    m_add->setGeometry(bridge::new_tab_place(tabs, gap, row->width() - gap, size.width(), gap), m_tabs->y() + (m_tabs->height() - size.height()) / 2, size.width(), size.height());
    m_add->raise();
}

bool Pane::tabsEvent(QEvent *event) {
    const auto type = event->type();
    if (type != QEvent::MouseButtonPress && type != QEvent::MouseMove && type != QEvent::MouseButtonRelease)
        return false;
    auto *e = static_cast<QMouseEvent *>(event);
    const QPoint pos = e->position().toPoint();
    if (type == QEvent::MouseButtonPress) {
        const int tab = m_tabs->tabAt(pos);
        m_tab = e->button() == Qt::LeftButton ? tab : -1;
        if (e->button() == Qt::MiddleButton && tab >= 0) {
            bridge::user_tab_middle(m_side, tab);
            return true;
        }
    } else if (type == QEvent::MouseMove && m_tab >= 0) {
        // Along the bar it only changes its place there.
        const int far = 2 * QApplication::startDragDistance();
        if (m_tabs->rect().adjusted(-far, -far, far, far).contains(pos))
            return false;
        // The bar lets go of it first.
        QMouseEvent up(QEvent::MouseButtonRelease, e->position(), e->globalPosition(), Qt::LeftButton, Qt::NoButton, e->modifiers());
        QApplication::sendEvent(m_tabs, &up);
        dragTab(m_tabs->currentIndex());
        return true;
    } else if (type == QEvent::MouseButtonRelease) {
        m_tab = -1;
    }
    return false;
}

void Pane::dragTab(int tab) {
    auto *data = new QMimeData;
    data->setData(TabMime, "tab");
    // Drawn here: the tab in the bar may still be on its way back.
    const QString text = fontMetrics().elidedText(m_tabs->tabText(tab), Qt::ElideMiddle, ui::chars(30));
    const int gap = ui::unit(), size = style()->pixelMetric(QStyle::PM_SmallIconSize);
    const QSize all(3 * gap + size + fontMetrics().horizontalAdvance(text), size + 2 * gap);
    QPixmap picture(all * devicePixelRatioF());
    picture.setDevicePixelRatio(devicePixelRatioF());
    picture.fill(palette().color(QPalette::Window));
    QPainter p(&picture);
    p.setPen(palette().color(QPalette::Mid));
    p.drawRect(QRect(QPoint(), all).adjusted(0, 0, -1, -1));
    m_tabs->tabIcon(tab).paint(&p, gap, gap, size, size);
    p.setPen(palette().color(QPalette::WindowText));
    p.drawText(QRect(2 * gap + size, 0, all.width(), all.height()), Qt::AlignVCenter, text);
    p.end();
    auto *drag = new QDrag(this);
    drag->setMimeData(data);
    drag->setPixmap(picture);
    drag->setHotSpot(QPoint(all.width() / 2, all.height() / 2));
    dragged = {this, tab, {}};
    drag->exec(Qt::MoveAction);
    dragged = {nullptr, -1, {}};
}

// Tabs that were added while the pane was hidden have places for a bar without a width. A change of the style makes the
// bar arrange them again.
void Pane::showEvent(QShowEvent *event) {
    QWidget::showEvent(event);
    QMetaObject::invokeMethod(this, [this] {
        QEvent changed(QEvent::StyleChange);
        QCoreApplication::sendEvent(m_tabs, &changed);
        placeAdd();
    }, Qt::QueuedConnection);
}

// ---- the path and the filter --------------------------------------------------------------

void Pane::makePath() {
    // One button for each folder, as Dolphin has them.
    m_path = new QWidget(this);
    m_path->setObjectName(QStringLiteral("pathbar"));
    m_path->setAttribute(Qt::WA_StyledBackground);
    auto *in = new QHBoxLayout(m_path);
    in->setContentsMargins(ui::unit(), ui::unit() / 3, ui::unit(), ui::unit() / 3);
    in->setSpacing(0);
    m_above = new QToolButton(m_path);
    m_above->setIcon(QIcon::fromTheme(QStringLiteral("arrow-left-double")));
    m_above->setToolTip(word::FOLDERS_ABOVE);
    m_above->setAutoRaise(true);
    connect(m_above, &QToolButton::pressed, this, [this] {
        MainWindow::the()->press(m_above, [this](bridge::At at) { bridge::user_crumbs(m_side, at); });
    });
    in->addWidget(m_above);
    m_names = new QWidget(m_path);
    // It does not make the pane as wide as the path.
    m_names->setMinimumWidth(1);
    m_names->installEventFilter(this);
    auto *names = new QHBoxLayout(m_names);
    names->setContentsMargins(0, 0, 0, 0);
    names->setSpacing(0);
    names->addStretch(1);
    in->addWidget(m_names, 1);
    m_editPath = new QToolButton(m_path);
    m_editPath->setIcon(look::button(QStringLiteral("edit")));
    m_editPath->setToolTip(word::EDIT_PATH);
    m_editPath->setAutoRaise(true);
    connect(m_editPath, &QToolButton::clicked, this, [this] { bridge::user_path_edit(m_side, true); });
    in->addWidget(m_editPath);
    m_pathField = new Field(m_path, [this](bridge::Text key, bridge::Held held, bridge::Text text) { return bridge::user_path_key(m_side, key, held, text); });
    m_pathField->setAccessibleName(word::PATH);
    m_pathField->installEventFilter(this);
    m_pathField->hide();
    in->addWidget(m_pathField, 1);
    layout()->addWidget(m_path);

    m_filterBar = new QWidget(this);
    auto *row = new QHBoxLayout(m_filterBar);
    row->setContentsMargins(ui::unit(), ui::unit() / 3, ui::unit(), ui::unit() / 3);
    m_filter = new Field(m_filterBar, [this](bridge::Text key, bridge::Held held, bridge::Text) { return bridge::user_filter_key(m_side, key, held); });
    m_filter->setPlaceholderText(word::FILTER_HINT);
    m_filter->addAction(look::button(QStringLiteral("filter")), QLineEdit::LeadingPosition);
    m_filter->installEventFilter(this);
    connect(m_filter, &QLineEdit::textEdited, this, [this](const QString &text) { bridge::user_filter(m_side, text.toUtf8()); });
    row->addWidget(m_filter);
    auto *close = new QToolButton(m_filterBar);
    close->setIcon(QIcon::fromTheme(QStringLiteral("dialog-close")));
    close->setToolTip(word::SHOW_EVERYTHING);
    close->setAutoRaise(true);
    connect(close, &QToolButton::clicked, this, [this] { bridge::user_filter_close(m_side, false); });
    row->addWidget(close);
    m_filterBar->hide();
    layout()->addWidget(m_filterBar);
    drawPath();
}

void Pane::drawPath() {
    const QColor window = look::colour(&look::Colours::bar, palette().color(QPalette::Window));
    m_path->setStyleSheet(QStringLiteral("#pathbar { background: %1; border-bottom: 1px solid %2; }").arg(window.name(), palette().color(QPalette::Mid).name()));
}

void Pane::showCrumbs(const bridge::List<bridge::Crumb> &crumbs) {
    QStringList now;
    for (const bridge::Crumb &c : crumbs)
        now << c.text << c.tip << (c.sign ? QStringLiteral("›") : QString());
    if (now == m_shownCrumbs)
        return;
    m_shownCrumbs = now;
    for (const Name &c : std::as_const(m_crumbs)) {
        // One of them may have been clicked.
        c.button->hide();
        c.button->deleteLater();
        delete c.sign;
    }
    m_crumbs.clear();
    auto *in = static_cast<QHBoxLayout *>(m_names->layout());
    for (const bridge::Crumb &c : crumbs) {
        QLabel *sign = nullptr;
        if (c.sign) {
            sign = new QLabel(QStringLiteral("›"), m_names);
            sign->setEnabled(false);
            in->insertWidget(in->count() - 1, sign);
        }
        auto *b = new QToolButton(m_names);
        b->setText(c.text);
        b->setAutoRaise(true);
        b->setToolTip(c.tip);
        if (c.last) {
            QFont f = b->font();
            f.setBold(true);
            b->setFont(f);
        } else {
            QPalette pale = b->palette();
            pale.setColor(QPalette::ButtonText, palette().color(QPalette::Disabled, QPalette::WindowText));
            b->setPalette(pale);
        }
        connect(b, &QToolButton::clicked, this, [this, n = m_crumbs.size()] { bridge::user_crumb(m_side, n); });
        in->insertWidget(in->count() - 1, b);
        m_crumbs.append({sign, b, c.text});
    }
    fitCrumbs();
}

void Pane::fitCrumbs() {
    const int room = m_names->width();
    int used = 0;
    bool fits = true;
    for (qsizetype n = m_crumbs.size() - 1; n >= 0; --n) {
        const Name &c = m_crumbs[n];
        const bool last = n == m_crumbs.size() - 1;
        c.button->setText(c.text);
        // “/” alone would be a narrow one.
        c.button->setMinimumWidth(c.button->sizeHint().height());
        int width = qMax(c.button->sizeHint().width(), c.button->minimumWidth());
        if (last && width > room) {
            const QFontMetrics f(c.button->font());
            c.button->setText(f.elidedText(c.text, Qt::ElideMiddle, room - (width - f.horizontalAdvance(c.text))));
            width = room;
        }
        used += width;
        fits = fits && (last || used <= room);
        c.button->setVisible(fits);
        if (c.sign) {
            // The first that is seen has nothing before it.
            used += c.sign->sizeHint().width();
            c.sign->setVisible(fits && used <= room);
        }
    }
    m_above->setVisible(!m_editing && !fits);
}

void Pane::showPath(const bridge::Pane &p) {
    showCrumbs(p.crumbs);
    if (std::exchange(m_editing, p.editing) == p.editing)
        return;
    const bool keys = m_pathField->hasFocus();
    m_names->setVisible(!m_editing);
    m_editPath->setVisible(!m_editing);
    m_pathField->setVisible(m_editing);
    fitCrumbs();
    if (m_editing) {
        m_pathField->setText(p.path);
        m_pathField->selectAll();
        m_pathField->setFocus();
    } else if (keys) {
        focusList();
    }
}

// ---- the files ----------------------------------------------------------------------------

void Pane::setUp(QAbstractItemView *view, RowsModel *model) {
    view->setModel(model);
    view->setItemDelegate(m_delegate);
    RowDelegate::selects(view);
    view->setEditTriggers(QAbstractItemView::NoEditTriggers);
    view->setFrameShape(QFrame::NoFrame);
    view->installEventFilter(this);
    view->viewport()->installEventFilter(this);
}

QListView *Pane::beside(QWidget *parent) {
    auto *view = new QListView(parent);
    view->setModel(new RowsModel(RowsModel::Of::Files, view));
    view->setItemDelegate(m_delegate);
    RowDelegate::selects(view);
    view->setEditTriggers(QAbstractItemView::NoEditTriggers);
    view->setFrameShape(QFrame::NoFrame);
    connect(view, &QAbstractItemView::clicked, this, [this](const QModelIndex &i) { tellBeside(i, false); });
    connect(view, &QAbstractItemView::doubleClicked, this, [this](const QModelIndex &i) { tellBeside(i, true); });
    return view;
}

void Pane::tellBeside(const QModelIndex &row, bool twice) {
    // -1: the one that is selected.
    bridge::user_side_row(m_side, m_before.indexOf(static_cast<QListView *>(sender())), row.row(), twice);
}

void Pane::showBeside(const bridge::Pane &p) {
    const auto files = [](QListView *view) { return static_cast<RowsModel *>(view->model()); };
    const qsizetype count = p.before.size;
    const bool changed = m_before.size() != count;
    while (m_before.size() > count)
        m_before.takeLast()->deleteLater();
    while (m_before.size() < count) {
        QListView *view = beside(m_columns);
        view->setFont(m_middle->font());
        m_columns->insertWidget(int(m_before.size()), view);
        view->show();
        m_before << view;
    }
    for (qsizetype n = 0; n < count; ++n)
        files(m_before[n])->setFiles(p.before[n]);
    files(m_after)->setFiles(p.after);
    if (changed)
        m_columns->setSizes(QList<int>(m_columns->count(), 1));
}

void Pane::makeViews() {
    m_pages = new QStackedWidget(this);
    m_views = new QStackedWidget(m_pages);
    m_delegate = new RowDelegate(this);
    m_rows = new RowsModel(RowsModel::Of::Files, this);

    m_list = new QTreeView(m_views);
    m_list->setRootIsDecorated(false);
    m_list->setItemsExpandable(false);
    m_list->setUniformRowHeights(true);
    m_list->setAllColumnsShowFocus(true);
    setUp(m_list, m_rows);
    QHeaderView *h = m_list->header();
    h->setStretchLastSection(false);
    h->setSectionsMovable(true);
    h->setSectionsClickable(true);
    h->setSortIndicatorShown(true);
    h->setContextMenuPolicy(Qt::CustomContextMenu);
    connect(h, &QWidget::customContextMenuRequested, this, [this, h](const QPoint &pos) {
        bridge::user_head_menu(m_side, m_rows->columnId(h->logicalIndexAt(pos)).toUtf8(), MainWindow::at(h, pos));
    });
    connect(h, &QHeaderView::sectionClicked, this, [this](int column) { bridge::user_head(m_side, m_rows->columnId(column).toUtf8()); });
    connect(h, &QHeaderView::sectionMoved, this, [this, h](int column, int from, int to) {
        if (m_setting)
            return;
        // The order comes back as that of the model.
        const float x = h->sectionPosition(column) + (to > from ? h->sectionSize(column) - 1 : 0);
        m_setting = true;
        h->moveSection(to, from);
        m_setting = false;
        bridge::user_head_moved(m_side, m_rows->columnId(column).toUtf8(), x);
    });
    h->viewport()->setMouseTracking(true);
    h->viewport()->installEventFilter(this);
    m_views->addWidget(m_list);

    m_icons = new QListView(m_views);
    setUp(m_icons, m_rows);
    m_icons->setItemDelegate(new RowDelegate(m_icons));
    m_icons->setViewMode(QListView::IconMode);
    m_icons->setResizeMode(QListView::Adjust);
    m_icons->setMovement(QListView::Static);
    m_icons->setIconSize(QSize(48, 48));
    m_icons->setGridSize(QSize(ui::chars(15), 48 + 2 * fontMetrics().lineSpacing() + ui::unit()));
    m_icons->setWordWrap(true);
    m_views->addWidget(m_icons);

    m_columns = new QSplitter(Qt::Horizontal, m_views);
    m_middle = new QListView(m_columns);
    setUp(m_middle, m_rows);
    m_after = beside(m_columns);
    m_views->addWidget(m_columns);
    m_pages->addWidget(m_views);

    // Over the list, which still takes drops and its menu.
    m_empty = ui::empty(QString(), m_views);
    m_empty->setAttribute(Qt::WA_TransparentForMouseEvents);
    m_views->installEventFilter(this);

    m_pages->addWidget(ui::empty(word::LOADING, m_pages));

    auto *page = new QWidget(m_pages);
    auto *in = new QVBoxLayout(page);
    in->addStretch(1);
    m_messageIcon = new QLabel(page);
    m_messageIcon->setAlignment(Qt::AlignCenter);
    in->addWidget(m_messageIcon);
    m_message = new QLabel(page);
    m_message->setWordWrap(true);
    m_message->setAlignment(Qt::AlignCenter);
    m_message->setTextInteractionFlags(Qt::TextSelectableByMouse);
    in->addWidget(m_message);
    m_ways = new QHBoxLayout;
    m_ways->addStretch(1);
    m_ways->addStretch(1);
    in->addLayout(m_ways);
    in->addStretch(1);
    m_pages->addWidget(page);
    static_cast<QVBoxLayout *>(layout())->addWidget(m_pages, 1);
}

QAbstractItemView *Pane::view() const {
    if (m_views->currentWidget() == m_list)
        return m_list;
    return m_views->currentWidget() == m_icons ? m_icons : m_middle;
}

void Pane::takeSummary(std::initializer_list<QWidget *> parts) {
    QLayout *line = m_statusBar->layout();
    for (QWidget *w : parts)
        if (w->parentWidget() != m_statusBar) {
            // Another parent hides it.
            const bool shown = !w->isHidden();
            line->addWidget(w);
            w->setVisible(shown);
        }
}

void Pane::showWays(const bridge::List<bridge::Btn> &ways) {
    QStringList now;
    for (const bridge::Btn &b : ways)
        now << b.id << b.label << b.icon << b.tip << QString::number(b.enabled);
    if (std::exchange(m_shownWays, now) == now)
        return;
    while (m_ways->count() > 2) {
        QLayoutItem *item = m_ways->takeAt(1);
        // One of them may have been clicked.
        item->widget()->hide();
        item->widget()->deleteLater();
        delete item;
    }
    for (const bridge::Btn &b : ways) {
        auto *w = new QPushButton(look::button(b.icon), b.label);
        w->setToolTip(b.tip);
        w->setEnabled(b.enabled);
        connect(w, &QPushButton::clicked, this, [this, id = b.id.bytes()] { bridge::user_way(m_side, id); });
        m_ways->insertWidget(m_ways->count() - 1, w);
    }
}

void Pane::focusList() { view()->setFocus(); }

int Pane::headHeight() const { return m_list->header()->height(); }

// Its titles and their font make its height; it keeps the one it had when they change.
void Pane::fitHead() {
    QHeaderView *h = m_list->header();
    h->headerDataChanged(Qt::Horizontal, 0, 0);
    emit h->geometriesChanged();
}

void Pane::showColumns(const bridge::Pane &p) {
    m_setting = true;
    QHeaderView *h = m_list->header();
    if (m_rows->setColumns(p.columns))
        fitHead();
    for (int i = 0; i < int(p.columns.size); ++i) {
        const bridge::Column &c = p.columns[i];
        const int width = qRound(c.width);
        h->setSectionResizeMode(i, width ? QHeaderView::Fixed : QHeaderView::Stretch);
        if (width && h->sectionSize(i) != width)
            h->resizeSection(i, width);
        if (c.sort != bridge::Sort::None)
            h->setSortIndicator(i, c.sort == bridge::Sort::Down ? Qt::DescendingOrder : Qt::AscendingOrder);
    }
    m_setting = false;
}

void Pane::show(const bridge::Pane &p, const bridge::Spot &s) {
    showTabs(p.tabs);
    if (m_tabs->property("used").toBool() != p.active) {
        m_tabs->setProperty("used", p.active);
        m_tabs->update();
    }
    showPath(p);

    if (m_filter->text() != QString(p.filter))
        m_filter->setText(p.filter);
    if (m_filterBar->isHidden() == p.filtering) {
        m_filterBar->setVisible(p.filtering);
        if (p.filtering)
            m_filter->setFocus();
    }

    QWidget *before = m_views->currentWidget();
    const bool keys = before->isAncestorOf(QApplication::focusWidget());
    switch (p.mode) {
    case bridge::ViewMode::List:
        m_views->setCurrentWidget(m_list);
        break;
    case bridge::ViewMode::Icons:
        m_views->setCurrentWidget(m_icons);
        break;
    case bridge::ViewMode::Columns:
        m_views->setCurrentWidget(m_columns);
        showBeside(p);
        break;
    }
    if (keys && before != m_views->currentWidget())
        focusList();

    m_rowHeight = p.row_height;
    const QSize icon(qRound(p.icon_size), qRound(p.icon_size));
    m_list->setAlternatingRowColors(p.zebra);
    for (QAbstractItemView *v : findChildren<QAbstractItemView *>())
        if (v != m_icons && v->iconSize() != icon)
            v->setIconSize(icon);
    showColumns(p);
    QScrollBar *bar = view()->verticalScrollBar();
    if (p.rows != m_rows->list()) {
        m_places.insert(m_rows->list(), bar->value());
        m_rows->setList(p.rows);
        m_list->doItemsLayout();
        bar->setValue(m_places.value(p.rows));
    }

    switch (p.state) {
    case bridge::PaneState::List:
        m_pages->setCurrentIndex(ListPage);
        break;
    case bridge::PaneState::Loading:
        m_pages->setCurrentIndex(LoadingPage);
        break;
    case bridge::PaneState::Message:
        m_pages->setCurrentIndex(MessagePage);
        break;
    }
    m_message->setText(p.message);
    m_messageIcon->setPixmap(look::named(p.message_icon).pixmap(48, 48));
    m_messageIcon->setVisible(!p.message_icon.empty());
    showWays(p.ways);
    m_empty->setText(p.empty);
    m_empty->setVisible(!p.empty.empty());
    m_empty->raise();

    m_statusBar->setVisible(p.status_bar);
    m_status->setText(s.status);
    m_current = s.scroll_row;
    if (std::exchange(m_topTick, s.top_tick) != s.top_tick)
        bar->setValue(0);
    if (std::exchange(m_scrollTick, s.scroll_tick) != s.scroll_tick)
        view()->scrollTo(m_rows->index(m_current, 0));
    tellSize();
    static_cast<Tabs *>(m_tabs)->mark(int(p.landing));
    // Around the pane, or the row that files would go into.
    const QWidget *port = view()->viewport();
    QRect into = p.into < 0 ? QRect() : view()->visualRect(m_rows->index(int(p.into), 0));
    if (view() == m_list)
        into = QRect(0, into.y(), port->width(), into.height());
    m_drop->setGeometry(p.into < 0 ? rect() : (into & port->rect()).translated(port->mapTo(this, QPoint())));
    m_drop->setVisible(p.drop || p.into >= 0);
}

void Pane::redraw(const bridge::Theme &t) {
    m_tabs->setExpanding(t.wide_tabs);
    // The line below the tabs belongs to those of the desktop.
    m_tabs->setDrawBase(!t.window);
    // The size of the close buttons goes with the theme.
    for (int i = 0; i < m_tabs->count(); ++i)
        if (QWidget *close = closeButton(i))
            close->resize(close->sizeHint());
    // And so does their place, which the bar only calculates when it lays out its tabs.
    QEvent changed(QEvent::StyleChange);
    QCoreApplication::sendEvent(m_tabs, &changed);
    placeAdd();
    QFont f = QApplication::font("QAbstractItemView");
    if (f.pointSizeF() > 0)
        f.setPointSizeF(f.pointSizeF() * t.list_text);
    else
        f.setPixelSize(qMax(1, int(f.pixelSize() * t.list_text)));
    for (QAbstractItemView *v : findChildren<QAbstractItemView *>())
        if (v != m_icons && v->font() != f)
            v->setFont(f);
    fitHead();
    m_shownCrumbs.clear();
    drawPath();
}

// The keys that go by pages count with the height of a row that shellship-ui has; those of the desktop's style differ.
void Pane::tellSize() {
    const int row = m_list->sizeHintForRow(0), head = headHeight();
    const float scale = row > 0 && m_rowHeight > 0 ? m_rowHeight / row : 1;
    bridge::user_pane_size(m_side, m_list->width(), head + (view()->height() - head) * scale);
}

// ---- the header ---------------------------------------------------------------------------

float Pane::textWidth(const QString &text, bridge::ListText of) const {
    const QStyle *s = m_list->style();
    if (of == bridge::ListText::Title)
        return m_list->header()->fontMetrics().horizontalAdvance(text) + 2 * s->pixelMetric(QStyle::PM_HeaderMargin, nullptr, m_list->header()) + s->pixelMetric(QStyle::PM_HeaderMarkSize, nullptr, m_list->header());
    QFont f = m_list->font();
    if (of == bridge::ListText::Mono) {
        // As RowsModel has it.
        f = QFont(QStringLiteral("monospace"));
        f.setStyleHint(QFont::Monospace);
        f.resolve(m_list->font());
    }
    return QFontMetrics(f).horizontalAdvance(text);
}

int Pane::besideText(bool picture) const {
    QStyleOptionViewItem o;
    o.initFrom(m_list);
    o.font = m_list->font();
    o.fontMetrics = QFontMetrics(o.font);
    o.features = QStyleOptionViewItem::HasDisplay;
    if (picture) {
        o.features |= QStyleOptionViewItem::HasDecoration;
        o.decorationSize = m_list->iconSize();
    }
    o.text = QStringLiteral("x");
    return m_list->style()->sizeFromContents(QStyle::CT_ItemViewItem, &o, QSize(), m_list).width() - o.fontMetrics.horizontalAdvance(o.text) + 2;
}

int Pane::edgeAt(int x) const {
    const QHeaderView *h = m_list->header();
    const int reach = qMax(4, h->style()->pixelMetric(QStyle::PM_HeaderGripMargin, nullptr, h));
    for (int i = 1; i < h->count(); ++i)
        if (qAbs(h->sectionViewportPosition(i) - x) <= reach)
            return i;
    return 0;
}

// Qt would move the other edge of a column, because the names take the rest.
bool Pane::headerEvent(QEvent *event) {
    QHeaderView *h = m_list->header();
    const auto type = event->type();
    if (type == QEvent::Leave && !m_edge)
        h->viewport()->unsetCursor();
    if (type != QEvent::MouseButtonPress && type != QEvent::MouseMove && type != QEvent::MouseButtonRelease && type != QEvent::MouseButtonDblClick)
        return false;
    auto *e = static_cast<QMouseEvent *>(event);
    const int x = e->position().toPoint().x();
    if (m_edge && (type == QEvent::MouseMove || type == QEvent::MouseButtonRelease)) {
        const bool end = type == QEvent::MouseButtonRelease;
        bridge::user_head_width(m_side, m_edge, end ? 0 : x + m_grip - h->sectionViewportPosition(m_edge), end);
        if (end)
            m_edge = 0;
        return true;
    }
    const int edge = e->buttons() == Qt::NoButton || e->button() == Qt::LeftButton ? edgeAt(x) : 0;
    if (!edge) {
        if (type == QEvent::MouseMove && h->viewport()->cursor().shape() == Qt::SplitHCursor)
            h->viewport()->unsetCursor();
        return false;
    }
    if (type == QEvent::MouseMove) {
        h->viewport()->setCursor(Qt::SplitHCursor);
    } else if (type == QEvent::MouseButtonDblClick) {
        bridge::user_head_fit(m_side, edge);
    } else if (type == QEvent::MouseButtonPress) {
        m_edge = edge;
        m_grip = h->sectionViewportPosition(edge) - x;
    }
    return true;
}

// ---- the pointer --------------------------------------------------------------------------

bool Pane::sideButton(QMouseEvent *event) {
    if (event->button() == Qt::BackButton)
        bridge::user_back(m_side);
    else if (event->button() == Qt::ForwardButton)
        bridge::user_forward(m_side);
    else
        return false;
    return true;
}

// From the keyboard the menu is for the selection, wherever the pointer or the middle of the list is.
void Pane::menuAt(QAbstractItemView *view) {
    const QRect all = view->viewport()->rect(), row = view->visualRect(m_rows->index(m_current, 0));
    const QPoint at(qBound(all.left(), row.left() + 40, all.right()), qBound(all.top(), row.bottom(), all.bottom()));
    bridge::user_keys_menu(m_side, MainWindow::at(view->viewport(), at));
}

bool Pane::listEvent(QAbstractItemView *view, QEvent *event) {
    QWidget *port = view->viewport();
    const auto held = QApplication::keyboardModifiers();
    const bool ctrl = held & Qt::ControlModifier, shift = held & Qt::ShiftModifier;
    switch (event->type()) {
    case QEvent::MouseButtonDblClick: {
        auto *e = static_cast<QMouseEvent *>(event);
        const int row = view->indexAt(e->position().toPoint()).row();
        if (e->button() == Qt::LeftButton && row >= 0 && !view->style()->styleHint(QStyle::SH_ItemView_ActivateItemOnSingleClick, nullptr, view))
            bridge::user_open(m_side, row);
        if (row >= 0)
            return true;
        [[fallthrough]];
    }
    case QEvent::MouseButtonPress: {
        auto *e = static_cast<QMouseEvent *>(event);
        view->setFocus(Qt::MouseFocusReason);
        const QPoint pos = e->position().toPoint();
        if (!sideButton(e) && e->button() == Qt::LeftButton) {
            m_press = Press{pos, view->indexAt(pos).row(), nullptr, {}};
            if (view == m_icons && m_press->row < 0) {
                m_press->band.reset(new QRubberBand(QRubberBand::Rectangle, port));
                for (int n = 0; ctrl && n < m_rows->rowCount(); ++n)
                    if (m_rows->row(n).selected)
                        m_press->kept << n;
            }
            bridge::user_press(m_side, m_press->row, ctrl, shift);
        }
        return true;
    }
    case QEvent::MouseMove: {
        if (!m_press)
            return false;
        const QPoint pos = static_cast<QMouseEvent *>(event)->position().toPoint();
        if (m_press->band) {
            const QRect band = QRect(m_press->from, pos).normalized();
            m_press->band->setGeometry(band);
            m_press->band->show();
            QList<uintptr_t> rows;
            for (int n = 0; n < m_rows->rowCount(); ++n)
                if (view->visualRect(m_rows->index(n, 0)).intersects(band) != m_press->kept.contains(n))
                    rows << n;
            bridge::user_choose(m_side, {rows.constData(), uintptr_t(rows.size())});
        } else if (m_press->row < 0) {
            // From below the files up: all from the last one to the one here.
            if (const int row = view->indexAt(pos).row(); row >= 0) {
                bridge::user_press(m_side, m_rows->rowCount() - 1, false, false);
                bridge::user_press(m_side, row, false, true);
            }
        } else if ((pos - m_press->from).manhattanLength() >= QApplication::startDragDistance()) {
            const Press p = *std::exchange(m_press, std::nullopt);
            dragged = {this, -1, p.from};
            bridge::user_lift(m_side, p.row);
            dragged = {nullptr, -1, {}};
        }
        return true;
    }
    case QEvent::MouseButtonRelease: {
        auto *e = static_cast<QMouseEvent *>(event);
        if (e->button() != Qt::LeftButton || !m_press)
            return true;
        const Press p = *std::exchange(m_press, std::nullopt);
        const QPoint pos = e->position().toPoint();
        if (p.row >= 0 && view->indexAt(pos).row() == p.row) {
            bridge::user_release(m_side, p.row, ctrl, shift);
            // As the desktop has it: a click opens.
            if (!ctrl && !shift && !m_rows->row(p.row).header && view->style()->styleHint(QStyle::SH_ItemView_ActivateItemOnSingleClick, nullptr, view))
                bridge::user_open(m_side, p.row);
        }
        return true;
    }
    case QEvent::ContextMenu: {
        auto *e = static_cast<QContextMenuEvent *>(event);
        if (e->reason() == QContextMenuEvent::Keyboard)
            menuAt(view);
        else
            bridge::user_menu(m_side, view->indexAt(e->pos()).row(), MainWindow::at(port, e->pos()));
        return true;
    }
    default:
        return false;
    }
}

bool Pane::eventFilter(QObject *watched, QEvent *event) {
    const auto type = event->type();
    if (m_list && watched == m_list->header()->viewport())
        return headerEvent(event);
    if (watched == m_views) {
        if (type == QEvent::Resize) {
            m_empty->setGeometry(m_views->rect());
            QMetaObject::invokeMethod(this, &Pane::tellSize, Qt::QueuedConnection);
        }
        return false;
    }
    if (watched == m_names) {
        if (type == QEvent::Resize)
            QMetaObject::invokeMethod(this, &Pane::fitCrumbs, Qt::QueuedConnection);
        else if (type == QEvent::MouseButtonPress && static_cast<QMouseEvent *>(event)->button() == Qt::LeftButton)
            bridge::user_path_edit(m_side, true);
        else if (type == QEvent::ContextMenu)
            bridge::user_crumbs(m_side, MainWindow::at(m_names, static_cast<QContextMenuEvent *>(event)->pos()));
        else
            return false;
        return type != QEvent::Resize;
    }
    if (watched == m_pathField && type == QEvent::FocusOut) {
        // Its own menu and another window leave it as it is.
        const auto why = static_cast<QFocusEvent *>(event)->reason();
        if (m_editing && why != Qt::PopupFocusReason && why != Qt::ActiveWindowFocusReason)
            bridge::user_path_edit(m_side, false);
    }
    if (type == QEvent::FocusIn)
        bridge::user_focused(m_side);
    if (auto *v = qobject_cast<QAbstractItemView *>(watched)) {
        if (type == QEvent::KeyPress) {
            auto *k = static_cast<QKeyEvent *>(event);
            if (k->key() == Qt::Key_F10 && k->modifiers() == Qt::ShiftModifier)
                menuAt(v);
            // The key for the menu gives an event of its own.
            else if (k->key() != Qt::Key_Menu)
                MainWindow::key(k);
            return true;
        }
        return type == QEvent::ContextMenu && listEvent(v, event);
    }
    if (auto *v = qobject_cast<QAbstractItemView *>(watched->parent()))
        return listEvent(v, event);

    // The tabs, what is beside them and the text below: a click there makes this the pane that is used, and the files get
    // the keys.
    if (watched == m_tabs || watched == m_tabs->parent()) {
        // The row and the tabs get their places one after the other: "+" comes last.
        if (type == QEvent::Resize || type == QEvent::LayoutRequest || type == QEvent::Show || type == QEvent::StyleChange || type == QEvent::FontChange)
            QMetaObject::invokeMethod(this, &Pane::placeAdd, Qt::QueuedConnection);
    }
    if (watched == m_filter || watched == m_pathField)
        return false;
    if (type == QEvent::MouseButtonPress)
        bridge::user_touch(m_side);
    else if (type == QEvent::MouseButtonRelease)
        focusList();
    return watched == m_tabs && tabsEvent(event);
}

void Pane::changeEvent(QEvent *event) {
    QWidget::changeEvent(event);
    if (event->type() == QEvent::PaletteChange)
        drawPath();
}

void Pane::mousePressEvent(QMouseEvent *event) {
    bridge::user_touch(m_side);
    if (!sideButton(event))
        QWidget::mousePressEvent(event);
}

// ---- dragged to the other pane, and from and to other programs ----------------------------

QPixmap Pane::pictureOfSelection(QPoint *corner) const {
    QAbstractItemView *v = view();
    QWidget *port = v->viewport();
    QList<QRect> parts;
    QRect all;
    for (int n = qMax(0, v->indexAt(QPoint(1, 1)).row()); n < m_rows->rowCount(); ++n) {
        const QModelIndex i = m_rows->index(n, 0);
        QRect r = v->visualRect(i);
        if (r.top() > port->height())
            break;
        r &= port->rect();
        if (!r.isEmpty() && m_rows->row(n).selected) {
            parts << r;
            all |= r;
        }
    }
    QPixmap picture(all.size() * devicePixelRatioF());
    picture.setDevicePixelRatio(devicePixelRatioF());
    picture.fill(Qt::transparent);
    QPainter p(&picture);
    // The row that they would go into is seen below it.
    p.setOpacity(0.7);
    for (const QRect &r : std::as_const(parts))
        p.drawPixmap(r.topLeft() - all.topLeft(), port->grab(r));
    *corner = all.topLeft();
    return picture;
}

int Pane::rowAt(const bridge::At &at) const {
    if (m_pages->currentIndex() != ListPage)
        return -1;
    const QWidget *port = view()->viewport();
    const QPoint pos = port->mapFrom(window(), QPoint(int(at.x), int(at.y)));
    return port->rect().contains(pos) ? view()->indexAt(pos).row() : -1;
}

bridge::Area Pane::tabPlace(int tab) const {
    const QRect r = m_tabs->tabRect(tab);
    const QPoint at = m_tabs->mapTo(window(), r.topLeft());
    return {float(at.x()), float(at.y()), float(r.width()), float(r.height())};
}

void Pane::drag(bridge::List<bridge::Text> uris, bool served) {
    auto *data = new QMimeData;
    QList<QUrl> urls;
    for (const bridge::Text &u : uris)
        urls << QUrl::fromEncoded(u.bytes());
    data->setUrls(urls);
    if (served)
        Extract::offer(data);
    QPoint corner;
    auto *drag = new QDrag(const_cast<Pane *>(dragged.from));
    drag->setMimeData(data);
    drag->setPixmap(dragged.from->pictureOfSelection(&corner));
    drag->setHotSpot(dragged.at - corner);
    const bool dropped = drag->exec(Qt::CopyAction) != Qt::IgnoreAction;
    if (served)
        Extract::end(dropped && !drag->target());
}

void Pane::dragEnterEvent(QDragEnterEvent *event) {
    dragMoveEvent(event);
    // Without this Qt never says that they moved on to a row that takes them.
    event->setAccepted(event->source() ? dragged.from != nullptr : !files(event->mimeData()).isEmpty());
}

void Pane::dragLeaveEvent(QDragLeaveEvent *) {
    bridge::user_over(nullptr);
    if (dragged.tab >= 0)
        bridge::user_tab_drag(dragged.from->m_side, dragged.tab, {-1, -1});
}

void Pane::dragMoveEvent(QDragMoveEvent *event) {
    const bridge::At at = MainWindow::at(this, event->position().toPoint());
    if (event->source() ? !dragged.from : files(event->mimeData()).isEmpty())
        return event->ignore();
    if (!(dragged.tab < 0 ? bridge::user_over(&at) : bridge::user_tab_drag(dragged.from->m_side, dragged.tab, at)))
        return event->ignore();
    event->setDropAction(event->modifiers() & Qt::ShiftModifier ? Qt::MoveAction : Qt::CopyAction);
    event->accept();
}

void Pane::dropEvent(QDropEvent *event) {
    event->acceptProposedAction();
    bridge::user_over(nullptr);
    const QPoint pos = event->position().toPoint();
    const bridge::At at = MainWindow::at(this, pos);
    const bool shift = event->modifiers() & Qt::ShiftModifier;
    if (dragged.tab < 0) {
        const Texts all(files(event->mimeData()));
        bridge::user_drop_files(all.list(), at, shift);
    } else {
        bridge::user_tab_drop(dragged.from->m_side, dragged.tab, at);
        focusList();
    }
}
