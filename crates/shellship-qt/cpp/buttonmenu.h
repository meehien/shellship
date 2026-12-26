// Every menu, filled by shellship-ui each time it opens. Its entries can have small buttons at their end, which can have a
// key too.
#pragma once

#include <QIcon>
#include <QKeySequence>
#include <QMenu>

#include "bridge.h"

class ButtonMenu : public QMenu {
    Q_OBJECT
public:
    // `source`: for bridge::menu_items.
    ButtonMenu(uint64_t source, QWidget *parent);
    ~ButtonMenu() override;
    void fill();
    // For the check of the layout: the highlight of a line, and those of the buttons in it.
    Q_INVOKABLE QList<QRect> places(QAction *a) const;

protected:
    void paintEvent(QPaintEvent *event) override;
    void mouseMoveEvent(QMouseEvent *event) override;
    void mousePressEvent(QMouseEvent *event) override;
    void mouseReleaseEvent(QMouseEvent *event) override;
    void keyPressEvent(QKeyEvent *event) override;

private:
    struct Button {
        QIcon icon;
        QString tip;
        QKeySequence key;
        bool always, closes;
        uint64_t press;
    };
    static QList<Button> buttons(const QAction *a);
    void add(const bridge::Item &item);
    void giveUp();
    QString withRoom(const QString &text, int buttons) const;
    QRect line(QAction *a) const;
    // `before`: how many buttons are after it, at the end of the line.
    QRect place(QAction *a, qsizetype before) const;
    // Which button of the entry there, -1: none.
    qsizetype at(const QPoint &pos) const;
    void use(const Button &b);

    uint64_t m_source;
    // The numbers of its entries.
    QList<uint64_t> m_kept;
};
