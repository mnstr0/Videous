// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <MpvAbstractItem>

#include <QString>
#include <QVariant>

// The video area. MpvQt does the drawing; this class only passes mpv's values
// on to QML, where src/qml/MpvVideo.qml gives them names and types.
class MpvItem : public MpvAbstractItem
{
    Q_OBJECT

public:
    explicit MpvItem(QQuickItem *parent = nullptr);

Q_SIGNALS:
    // One of mpv's values changed. `value` is undefined in QML when mpv has
    // nothing to report, such as the duration while no file is open.
    void mpvPropertyChanged(const QString &name, const QVariant &value);
    void playbackFailed();
};
