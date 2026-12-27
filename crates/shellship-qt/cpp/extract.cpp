#include "extract.h"

#include <QDBusConnection>
#include <QMimeData>
#include <QPointer>
#include <QTimer>

#include "bridge.h"

namespace {
QPointer<Extract> now;
}

void Extract::offer(QMimeData *data) {
    static int drags = 0;
    delete now;
    now = new Extract;
    const QString path = QStringLiteral("/DndExtract/%1").arg(drags++);
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.registerObject(path, now, QDBusConnection::ExportScriptableSlots))
        return;
    data->setData(QStringLiteral("application/x-kde-ark-dndextract-service"), bus.baseService().toUtf8());
    data->setData(QStringLiteral("application/x-kde-ark-dndextract-path"), path.toUtf8());
}

void Extract::end(bool dropped) {
    const auto gone = [] {
        delete now;
        bridge::bring_dragged({});
    };
    // Some programs ask only after they were let go.
    if (dropped && now)
        QTimer::singleShot(5000, now, gone);
    else
        gone();
}

// Any program of the user can ask; bring_dragged() says whether it may.
void Extract::extractSelectedFilesTo(const QString &folder) {
    if (!bridge::bring_dragged(folder.toUtf8()))
        sendErrorReply(QDBusError::InvalidArgs);
}
