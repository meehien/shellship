#include "sidebar.h"

#include <QApplication>
#include <QHeaderView>
#include <QMouseEvent>
#include <QPainter>
#include <QScrollBar>
#include <QStyledItemDelegate>

#include "layout.h"
#include "look.h"
#include "window.h"

namespace {
constexpr int Number = Qt::UserRole, Aside = Qt::UserRole + 1;

void tell(const QTreeWidgetItem *i, bool middle) {
    if (!i || !i->parent())
        return;
    const auto on = QApplication::keyboardModifiers();
    bridge::user_place(i->data(0, Number).toULongLong(), {on.testFlag(Qt::ControlModifier), on.testFlag(Qt::AltModifier), on.testFlag(Qt::ShiftModifier), on.testFlag(Qt::MetaModifier)}, middle);
}

// The name of a place, and in the paler colour where it is.
class Names : public QStyledItemDelegate {
public:
    using QStyledItemDelegate::QStyledItemDelegate;

    void paint(QPainter *p, const QStyleOptionViewItem &option, const QModelIndex &index) const override {
        QStyledItemDelegate::paint(p, option, index);
        const QString aside = index.data(Aside).toString();
        if (aside.isEmpty())
            return;
        QStyleOptionViewItem o = option;
        initStyleOption(&o, index);
        const QRect text = o.widget->style()->subElementRect(QStyle::SE_ItemViewItemText, &o, o.widget);
        const int used = o.fontMetrics.horizontalAdvance(o.text) + 2 * ui::unit();
        const QRect room(text.left() + used, text.top(), option.rect.right() - text.left() - used, text.height());
        if (room.width() < o.fontMetrics.averageCharWidth() * 4)
            return;
        p->save();
        p->setPen(o.palette.color(QPalette::Disabled, o.state & QStyle::State_Selected ? QPalette::HighlightedText : QPalette::Text));
        p->drawText(room, Qt::AlignRight | Qt::AlignVCenter, o.fontMetrics.elidedText(aside, Qt::ElideMiddle, room.width()));
        p->restore();
    }
};
} // namespace

Sidebar::Sidebar(QWidget *parent) : QTreeWidget(parent) {
    setHeaderHidden(true);
    // The second one has the state of a server.
    setColumnCount(2);
    header()->setStretchLastSection(false);
    header()->setMinimumSectionSize(0);
    header()->setSectionResizeMode(0, QHeaderView::Stretch);
    header()->setSectionResizeMode(1, QHeaderView::Fixed);
    header()->resizeSection(1, ui::icon() + ui::unit());
    setRootIsDecorated(false);
    setIndentation(8);
    setFrameShape(QFrame::NoFrame);
    setIconSize(QSize(ui::icon(), ui::icon()));
    setMinimumWidth(ui::chars(22));
    setContextMenuPolicy(Qt::CustomContextMenu);
    setItemDelegateForColumn(0, new Names(this));
    connect(this, &QTreeWidget::itemClicked, this, [](QTreeWidgetItem *i) { tell(i, false); });
    connect(this, &QWidget::customContextMenuRequested, this, [this](const QPoint &pos) {
        if (const QTreeWidgetItem *i = itemAt(pos); i && i->parent())
            bridge::user_place_menu(i->data(0, Number).toULongLong(), MainWindow::at(viewport(), pos));
    });
}

void Sidebar::mouseReleaseEvent(QMouseEvent *event) {
    if (event->button() == Qt::MiddleButton)
        return tell(itemAt(event->position().toPoint()), true);
    QTreeWidget::mouseReleaseEvent(event);
}

// Open again it marks nothing.
void Sidebar::showEvent(QShowEvent *event) {
    setCurrentItem(nullptr);
    QTreeWidget::showEvent(event);
}

void Sidebar::show(const bridge::List<bridge::Place> &places) {
    const int at = verticalScrollBar()->value();
    clear();
    QTreeWidgetItem *section = nullptr;
    quint64 n = 0;
    for (const bridge::Place &p : places) {
        QTreeWidgetItem *i;
        if (p.header) {
            i = section = new QTreeWidgetItem(this);
            i->setFlags(Qt::ItemIsEnabled);
            QFont f = i->font(0);
            f.setBold(true);
            i->setFont(0, f);
        } else {
            i = new QTreeWidgetItem(section);
            i->setIcon(0, p.colour ? look::dot(look::colour(p.colour)) : look::named(p.icon, look::colour(p.tint)));
            i->setToolTip(0, p.detail);
            i->setData(0, Aside, QString(p.aside));
            i->setIcon(1, look::link(p.link));
            if (p.link == bridge::Link::On)
                i->setToolTip(1, word::CONNECTED);
            // The tag that the list is narrowed to.
            i->setSelected(p.on);
        }
        i->setText(0, p.title);
        i->setData(0, Number, n++);
    }
    expandAll();
    verticalScrollBar()->setValue(at);
}
