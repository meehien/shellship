// Files on a server, for KDE's file managers: they know what KDE's Ark drags. That names an object on the session bus, and the
// program that the files are dropped on tells it the folder to put them in.
#pragma once

#include <QDBusContext>
#include <QObject>

class QMimeData;

// The object of one drag.
class Extract : public QObject, protected QDBusContext {
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.kde.ark.DndExtract")
public:
    // Say in this where the object is.
    static void offer(QMimeData *data);
    // They were let go on another program, or not.
    static void end(bool dropped);

public slots:
    Q_SCRIPTABLE void extractSelectedFilesTo(const QString &folder);
};
