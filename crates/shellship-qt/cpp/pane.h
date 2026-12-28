// A side of the window: its tabs, the path, the files and what they say below.
#pragma once

#include <QSet>
#include <QWidget>

#include "bridge.h"

class QAbstractItemView;
class QHBoxLayout;
class QLabel;
class QLineEdit;
class QListView;
class QPushButton;
class QRubberBand;
class QSplitter;
class QStackedWidget;
class QTabBar;
class QToolButton;
class QTreeView;
class RowDelegate;
class RowsModel;

class Pane : public QWidget {
    Q_OBJECT
public:
    Pane(int side, QWidget *parent);
    void show(const bridge::Pane &p, const bridge::Spot &s);
    // The theme is another.
    void redraw(const bridge::Theme &t);
    void focusList();
    int headHeight() const;
    // The transfers are in the status bar of this pane now, in this order.
    void takeSummary(std::initializer_list<QWidget *> parts);
    float textWidth(const QString &text, bridge::ListText of) const;
    // What a cell needs for more than its text.
    int besideText(bool picture) const;
    // Files of the pane whose row is being dragged; `served`: some are on a server.
    static void drag(bridge::List<bridge::Text> uris, bool served);
    // The row at a place of the window; below 0: none.
    int rowAt(const bridge::At &at) const;
    // Where a tab is in the window.
    bridge::Area tabPlace(int tab) const;
    // For the check of the layout: what is drawn of a tab.
    Q_INVOKABLE QRect tabShape(int tab) const;

protected:
    bool eventFilter(QObject *watched, QEvent *event) override;
    void changeEvent(QEvent *event) override;
    void showEvent(QShowEvent *event) override;
    void mousePressEvent(QMouseEvent *event) override;
    void dragEnterEvent(QDragEnterEvent *event) override;
    void dragMoveEvent(QDragMoveEvent *event) override;
    void dragLeaveEvent(QDragLeaveEvent *event) override;
    void dropEvent(QDropEvent *event) override;

private:
    void makeTabs();
    void makePath();
    void makeViews();
    void setUp(QAbstractItemView *view, RowsModel *model);
    QListView *beside(QWidget *parent);
    void tellBeside(const QModelIndex &row, bool twice);
    void showBeside(const bridge::Pane &p);
    void showTabs(const bridge::List<bridge::Tab> &tabs);
    QWidget *closeButton(int tab) const;
    void placeAdd();
    void showCrumbs(const bridge::List<bridge::Crumb> &crumbs);
    void drawPath();
    // The last folders that have room, and the others in a menu.
    void fitCrumbs();
    void showPath(const bridge::Pane &p);
    void showWays(const bridge::List<bridge::Btn> &ways);
    void fitHead();
    void showColumns(const bridge::Pane &p);
    void tellSize();
    // The left edge of a column that is under the pointer; 0: none.
    int edgeAt(int x) const;
    bool headerEvent(QEvent *event);
    bool tabsEvent(QEvent *event);
    void dragTab(int tab);
    QPixmap pictureOfSelection(QPoint *corner) const;
    bool listEvent(QAbstractItemView *view, QEvent *event);
    bool sideButton(QMouseEvent *event);
    void menuAt(QAbstractItemView *view);
    QAbstractItemView *view() const;

    const int m_side;
    QTabBar *m_tabs;
    QToolButton *m_add = nullptr;
    QWidget *m_path, *m_names;
    QToolButton *m_above, *m_editPath;
    QLineEdit *m_pathField;
    // A folder of the path, and what stands before it.
    struct Name {
        QLabel *sign;
        QToolButton *button;
        QString text;
    };
    QList<Name> m_crumbs;
    QStringList m_shownCrumbs;
    QWidget *m_filterBar;
    QLineEdit *m_filter;
    QStackedWidget *m_pages, *m_views;
    QTreeView *m_list = nullptr;
    QListView *m_icons, *m_middle;
    RowsModel *m_rows;
    // The folders above this one, and the one that is selected.
    QSplitter *m_columns;
    QList<QListView *> m_before;
    QListView *m_after;
    RowDelegate *m_delegate;
    QLabel *m_empty, *m_message, *m_messageIcon, *m_status;
    // With the transfers at its end in one of the panes.
    QWidget *m_statusBar;
    QHBoxLayout *m_ways;
    QStringList m_shownWays;
    QRubberBand *m_drop;
    bool m_editing = false;
    // The place in each list that was shown.
    QHash<quint64, int> m_places;
    int m_scrollTick = 0, m_topTick = 0, m_current = 0;
    float m_rowHeight = 0;
    // What is being done with the pointer: a row, a tab, and the edge of a column.
    struct Press {
        QPoint from;
        int row;
        // From an empty place among the icons, and the rows that were selected before.
        std::shared_ptr<QRubberBand> band;
        QSet<int> kept;
    };
    std::optional<Press> m_press;
    int m_tab = -1;
    int m_edge = 0; // the line that is dragged
    // From the pointer to the edge.
    int m_grip = 0;
    bool m_setting = false;
};
