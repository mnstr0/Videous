// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// Thin strips along the window's edges that resize it when dragged. The window
// has no desktop frame, so nothing else would.
Item {
    id: root

    readonly property int thickness: 5
    readonly property int corner: 12

    component Edge: MouseArea {
        required property int edges

        onPressed: root.Window.window.startSystemResize(edges)
    }

    Edge {
        edges: Qt.TopEdge
        cursorShape: Qt.SizeVerCursor
        width: parent.width
        height: root.thickness
    }
    Edge {
        edges: Qt.BottomEdge
        cursorShape: Qt.SizeVerCursor
        anchors.bottom: parent.bottom
        width: parent.width
        height: root.thickness
    }
    Edge {
        edges: Qt.LeftEdge
        cursorShape: Qt.SizeHorCursor
        width: root.thickness
        height: parent.height
    }
    Edge {
        edges: Qt.RightEdge
        cursorShape: Qt.SizeHorCursor
        anchors.right: parent.right
        width: root.thickness
        height: parent.height
    }
    Edge {
        edges: Qt.TopEdge | Qt.LeftEdge
        cursorShape: Qt.SizeFDiagCursor
        width: root.corner
        height: root.thickness
    }
    Edge {
        edges: Qt.TopEdge | Qt.RightEdge
        cursorShape: Qt.SizeBDiagCursor
        anchors.right: parent.right
        width: root.corner
        height: root.thickness
    }
    Edge {
        edges: Qt.BottomEdge | Qt.LeftEdge
        cursorShape: Qt.SizeBDiagCursor
        anchors.bottom: parent.bottom
        width: root.corner
        height: root.thickness
    }
    Edge {
        edges: Qt.BottomEdge | Qt.RightEdge
        cursorShape: Qt.SizeFDiagCursor
        anchors.bottom: parent.bottom
        anchors.right: parent.right
        width: root.corner
        height: root.thickness
    }
}
