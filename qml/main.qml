import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import QtQuick.Layouts
import com.spud.json

ApplicationWindow {
    id: window

    visible: true
    width: 1300
    height: 820
    title: "Spud"

    property bool isDarkMode: true
    color: isDarkMode ? "#1e1e1e" : "#f5f5f5"

    property string selectedJson: ""
    property string activeJsonPath: "$"
    property string fileSizeString: "Size: ---"
    property string loadTimeString: "Load: ---"

    GuiHandler {
        id: guiHandler
    }

    Component.onCompleted: {
        console.log("Loading JSON...")
        var path = "/home/slim/repos/saleem/rust/spud/src/json_viewer_engine/testdata/veryNested.json"
        guiHandler.load_file(path)
    }

    header: Column {
        width: parent.width
        spacing: 0

        MenuBar {
            width: parent.width

            Menu {
                title: "File"
                MenuItem {
                    text: "Open..."
                    onTriggered: fileDialog.open()
                }
                MenuSeparator {}
                MenuItem {
                    text: "Exit"
                    onTriggered: Qt.quit()
                }
            }

            Menu { title: "Edit" }

            Menu {
                title: "View"
                MenuItem { text: "Expand All\tShift+Alt+Right" }
                MenuItem { text: "Expand Next Level\tAlt+Right" }
                MenuSeparator {}
                MenuItem { text: "Collapse All\tShift+Alt+Left" }
                MenuItem { text: "Collapse Current Level\tAlt+Left" }
                MenuSeparator {}
                MenuItem { text: "Refresh\tF5" }
                MenuSeparator {}
                MenuItem { text: "Hide JSONPath Bar"; checkable: true }
                MenuItem { text: "Hide Status Bar"; checkable: true }
            }

            Menu { title: "Help" }
        }

        ToolBar {
            width: parent.width
            height: 40
            background: Rectangle {
                color: isDarkMode ? "#252526" : "#e0e0e0"
            }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 8
                anchors.rightMargin: 8
                spacing: 6

                ToolButton {
                    text: "Aa"
                    implicitWidth: 36
                    implicitHeight: 28
                    checkable: true
                    contentItem: Text {
                        text: parent.text
                        color: isDarkMode ? "#ffffff" : "#111111"
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        font: parent.font
                    }
                    background: Rectangle {
                        color: parent.checked 
                            ? (isDarkMode ? "#094771" : "#007acc") 
                            : (parent.hovered ? (isDarkMode ? "#2a2d2e" : "#d0d0d0") : "transparent")
                        radius: 3
                    }
                    onClicked: guiHandler.toggle_case_insensitive(checked)
                }

                ToolButton {
                    text: ".*"
                    implicitWidth: 36
                    implicitHeight: 28
                    checkable: true
                    contentItem: Text {
                        text: parent.text
                        color: isDarkMode ? "#ffffff" : "#111111"
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        font: parent.font
                    }
                    background: Rectangle {
                        color: parent.checked 
                            ? (isDarkMode ? "#094771" : "#007acc") 
                            : (parent.hovered ? (isDarkMode ? "#2a2d2e" : "#d0d0d0") : "transparent")
                        radius: 3
                    }
                }

                TextField {
                    id: searchField
                    Layout.fillWidth: true
                    implicitHeight: 28
                    placeholderText: "Search..."
                    color: isDarkMode ? "#d4d4d4" : "#111111"
                    placeholderTextColor: isDarkMode ? "#858585" : "#666666"
                    background: Rectangle {
                        color: isDarkMode ? "#3c3c3c" : "#ffffff"
                        border.color: isDarkMode ? "transparent" : "#cccccc"
                        radius: 3
                    }
                    onAccepted: guiHandler.search_keyword(text)
                }

                ToolButton {
                    text: "<"
                    implicitWidth: 32
                    implicitHeight: 28
                    contentItem: Text {
                        text: parent.text
                        color: isDarkMode ? "#ffffff" : "#111111"
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        font: parent.font
                    }
                    background: Rectangle {
                        color: parent.hovered ? (isDarkMode ? "#2a2d2e" : "#d0d0d0") : "transparent"
                        radius: 3
                    }
                    onClicked: guiHandler.previous_search_result()
                }

                ToolButton {
                    text: ">"
                    implicitWidth: 32
                    implicitHeight: 28
                    contentItem: Text {
                        text: parent.text
                        color: isDarkMode ? "#ffffff" : "#111111"
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        font: parent.font
                    }
                    background: Rectangle {
                        color: parent.hovered ? (isDarkMode ? "#2a2d2e" : "#d0d0d0") : "transparent"
                        radius: 3
                    }
                    onClicked: guiHandler.next_search_result()
                }

                Text {
                    id: searchPosition
                    Layout.preferredWidth: 55
                    text: "0/0"
                    color: isDarkMode ? "#cccccc" : "#333333"
                    font.pixelSize: 12
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }

                MenuSeparator {}

                // Theme Toggle Button
                ToolButton {
                    text: isDarkMode ? "🌙" : "☀️"
                    implicitWidth: 36
                    implicitHeight: 28
                    ToolTip.visible: hovered
                    ToolTip.text: "Toggle Dark/Light Mode"
                    contentItem: Text {
                        text: parent.text
                        color: isDarkMode ? "#ffffff" : "#111111"
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        font: parent.font
                    }
                    background: Rectangle {
                        color: parent.hovered ? (isDarkMode ? "#2a2d2e" : "#d0d0d0") : "transparent"
                        radius: 3
                    }
                    onClicked: isDarkMode = !isDarkMode
                }
            }
        }
    }

    FileDialog {
        id: fileDialog
        title: "Open JSON"
        nameFilters: ["JSON files (*.json)", "All files (*)"]
        onAccepted: {
            console.log("Selected:", selectedFile)
            guiHandler.load_file(selectedFile.toString())
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: isDarkMode ? "#1e1e1e" : "#ffffff"

            ListView {
                id: jsonListView
                anchors.fill: parent
                model: guiHandler
                currentIndex: -1
                boundsBehavior: Flickable.StopAtBounds

                Connections {
                    target: guiHandler

                    function onScrollToRow(row) {
                        jsonListView.currentIndex = row
                        jsonListView.positionViewAtIndex(row, ListView.Center)
                    }

                    function onSearchPositionChanged(current, total) {
                        searchPosition.text = current + "/" + total
                    }
                }

                ScrollBar.vertical: ScrollBar {
                    policy: ScrollBar.AlwaysOn
                }

                delegate: Rectangle {
                    id: rowDelegate

                    required property int index
                    required property int depth
                    required property bool hasChildren
                    required property bool expanded
                    required property bool searchHit
                    required property string displayLabel
                    required property string highlightedLabel

                    width: jsonListView.width
                    height: 26

                    color: searchHit 
                        ? (isDarkMode ? "#37373d" : "#d6d6d6")
                        : (ListView.isCurrentItem 
                            ? (isDarkMode ? "#2a2d2e" : "#cce4f7")
                            : (isDarkMode ? "transparent" : (index % 2 === 0 ? "#ffffff" : "#f7fbff")))

                    RowLayout {
                        anchors.fill: parent
                        spacing: 4

                        Item {
                            Layout.preferredWidth: 12 + depth * 16
                            Layout.fillHeight: true
                        }

                        Item {
                            Layout.preferredWidth: 18
                            Layout.fillHeight: true

                            Text {
                                anchors.centerIn: parent
                                text: hasChildren ? (expanded ? "▾" : "▸") : ""
                                color: isDarkMode ? "#858585" : "#555555"
                                font.pixelSize: 12
                                horizontalAlignment: Text.AlignHCenter
                                verticalAlignment: Text.AlignVCenter
                            }

                            MouseArea {
                                anchors.fill: parent
                                enabled: hasChildren
                                onClicked: function(mouse) {
                                    mouse.accepted = true
                                    if (expanded) {
                                        guiHandler.collapse_json_node(index)
                                    } else {
                                        guiHandler.expand_json_node(index)
                                    }
                                }
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            text: highlightedLabel
                            textFormat: Text.RichText
                            font.family: "Consolas"
                            font.pixelSize: 13
                            color: isDarkMode ? "#d4d4d4" : "#111111"
                            elide: Text.ElideRight
                            verticalAlignment: Text.AlignVCenter
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        z: -1

                        onClicked: {
                            jsonListView.currentIndex = index
                            let path = guiHandler.get_path(index)
                            activeJsonPath = path
                            selectedJson = displayLabel

                            if (mouse.button === Qt.RightButton) {
                                rowContextMenu.popup()
                            }
                        }
                    }

                    Menu {
                        id: rowContextMenu
                        MenuItem {
                            text: "Copy Key"
                            onTriggered: guiHandler.copy_text_to_clipboard(false, index)
                        }
                        MenuItem {
                            text: "Copy Value"
                            onTriggered: guiHandler.copy_text_to_clipboard(true, index)
                        }
                        MenuItem {
                            text: "Copy Path"
                            onTriggered: guiHandler.copy_path_to_clipboard(index)
                        }
                    }
                }
            }
        }

        // JSONPath Bar
        Rectangle {
            Layout.fillWidth: true
            height: 24
            color: isDarkMode ? "#181818" : "#f0f0f0"
            border.color: isDarkMode ? "#2d2d2d" : "#cccccc"
            border.width: 1

            Text {
                anchors.left: parent.left
                anchors.leftMargin: 10
                anchors.verticalCenter: parent.verticalCenter
                text: activeJsonPath
                color: isDarkMode ? "#9cdcfe" : "#005cc5"
                font.family: "Consolas"
                font.pixelSize: 12
            }
        }

        // Status Bar
        Rectangle {
            Layout.fillWidth: true
            height: 24
            color: isDarkMode ? "#007acc" : "#eaeaea"

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 10
                anchors.rightMargin: 10

                Text {
                    text: fileSizeString
                    color: isDarkMode ? "#ffffff" : "#333333"
                    font.pixelSize: 12
                    verticalAlignment: Text.AlignVCenter
                }

                Item { Layout.fillWidth: true }

                Text {
                    text: loadTimeString
                    color: isDarkMode ? "#ffffff" : "#333333"
                    font.pixelSize: 12
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }
    }
}
