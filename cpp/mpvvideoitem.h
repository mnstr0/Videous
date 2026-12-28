// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <MpvAbstractItem>

#include <QString>

// The video area shown in QML. MpvQt does the drawing; this class only adds
// what our QML needs to read.
class MpvVideoItem : public MpvAbstractItem
{
    Q_OBJECT
    // mpv's "hwdec-current": the decoder in use right now, "no" for software
    // decoding, or empty when nothing is playing.
    Q_PROPERTY(QString hwdecCurrent READ hwdecCurrent NOTIFY hwdecCurrentChanged)

public:
    explicit MpvVideoItem(QQuickItem *parent = nullptr);

    QString hwdecCurrent() const;

Q_SIGNALS:
    void hwdecCurrentChanged();
    void playbackFailed();

private:
    QString m_hwdecCurrent;
};
