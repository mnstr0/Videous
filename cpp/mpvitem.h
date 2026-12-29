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
    // Whether the desktop hides the window, for example because it is
    // minimized. (On Wayland, Qt can't tell "minimized" itself.)
    Q_PROPERTY(bool windowHidden READ isWindowHidden NOTIFY windowHiddenChanged)

public:
    explicit MpvItem(QQuickItem *parent = nullptr);

    bool isWindowHidden() const;
    bool eventFilter(QObject *object, QEvent *event) override;

    // Saves the picture on screen. mpv answers later with screenshotDone.
    Q_INVOKABLE void takeScreenshot();
    // Loads a subtitle file and shows it. Answers with subtitleAdded.
    Q_INVOKABLE void addSubtitle(const QString &path);
    // Makes mpv report "hwdec-current" again.
    Q_INVOKABLE void askForDecoder();
    // "English" for "en" or "eng".
    Q_INVOKABLE QString languageName(const QString &code) const;

Q_SIGNALS:
    // One of mpv's values changed. `value` is undefined in QML when mpv has
    // nothing to report, such as the duration while no file is open.
    void mpvPropertyChanged(const QString &name, const QVariant &value);
    void playbackFailed();
    void windowHiddenChanged();
    // `path` is empty if it failed.
    void screenshotDone(const QString &path);
    void subtitleAdded(bool worked);

private:
    bool m_windowHidden{false};
};
