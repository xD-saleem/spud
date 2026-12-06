import QtCore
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

    property bool isDarkMode: false
    color: isDarkMode ? "#1e1e1e" : "#f5f5f5"

    property string selectedJson: ""
    property string activeJsonPath: "$"
    property string fileSizeString: "Size: ---"
    property string loadTimeString: "Load: ---"
    property bool showJsonPathBar: true
    property bool showStatusBar: true

    Settings {
        id: appSettings
        property var recentFiles: []
    }

    function openJsonFile(fileUrl) {
        let path = fileUrl.toString()

        if (path.startsWith("file://")) {
            path = decodeURIComponent(path.replace(/^file:\/\//, ""))
        }

        // Remove duplicates if the file is already in the list
        let updated = appSettings.recentFiles.filter(item => item !== path)
        // Add to the front of the list
        updated.unshift(path)
        // Keep only the 5 most recent files
        appSettings.recentFiles = updated.slice(0, 5)

        guiHandler.load_file(path)
    }

    GuiHandler {
        id: guiHandler
    }

    FileDialog {
        id: fileDialog

        title: "Open JSON"
        nameFilters: ["JSON files (*.json)", "All files (*)"]

        onAccepted: {
            console.log("Selected:", selectedFile)
            window.openJsonFile(selectedFile)
        }
    }


    Dialog {
        id: aboutDialog
        title: "About Spud"
        modal: true
        anchors.centerIn: parent
        standardButtons: Dialog.Ok

        contentItem: Label {
            text: "Spud\nA JSON viewer"
            horizontalAlignment: Text.AlignHCenter
            padding: 16
        }
    }

    Timer {
        id: searchTimer
        interval: 20
        repeat: true
        running: false

        onTriggered: {
            const result = guiHandler.process_search_results()

            if (result.got_result)
                guiHandler.show_search_results()

            if (result.is_finished)
                stop()
        }
    }

    Component.onCompleted: {
        console.log("Loading JSON...")
        window.openJsonFile(
            "/home/slim/repos/saleem/rust/spud/src/json_viewer_engine/testdata/veryNested.json"
        )
    }

    header: Column {
        width: parent.width
        spacing: 0

        MenuBar {
            width: parent.width

            Menu {
                title: "File"

                MenuItem {
                    text: "New"
                    enabled: false // Requires a document-reset operation in GuiHandler.
                }
                MenuItem {
                    text: "Open..."
                    onTriggered: fileDialog.open()
                }

                Menu {
                    id: recentMenu
                    title: "Open Recent"
                    enabled: appSettings.recentFiles.length > 0

                    Instantiator {
                        model: appSettings.recentFiles
                        delegate: MenuItem {
                            text: modelData.split("/").pop()
                            onTriggered: window.openJsonFile(modelData)
                        }
                        onObjectAdded: (index, object) => recentMenu.insertItem(index, object)
                        onObjectRemoved: (index, object) => recentMenu.removeItem(object)
                    }

                    MenuSeparator {
                        visible: appSettings.recentFiles.length > 0
                    }
                    MenuItem {
                        text: "Clear Recent"
                        visible: appSettings.recentFiles.length > 0
                        onTriggered: appSettings.recentFiles = []
                    }
                }

                MenuSeparator {}
                MenuItem {
                    text: "Save"
                    enabled: false // No document-save API is currently exposed.
                }
                MenuItem {
                    text: "Save As..."
                    enabled: false
                }
                Menu {
                    title: "Export"
                    MenuItem { text: "Export as JSON"; enabled: false }
                    MenuItem { text: "Export selected node"; enabled: false }
                    MenuItem { text: "Export as CSV"; enabled: false }
                }
                MenuSeparator {}
                MenuItem { text: "Close"; enabled: false }
                MenuItem {
                    text: "Exit"
                    onTriggered: Qt.quit()
                }
            }

            Menu {
                title: "Edit"
                MenuItem {
                    text: "Copy Key"
                    enabled: jsonListView.currentIndex >= 0
                    onTriggered: guiHandler.copy_text_to_clipboard(false, jsonListView.currentIndex)
                }
                MenuItem {
                    text: "Copy Value"
                    enabled: jsonListView.currentIndex >= 0
                    onTriggered: guiHandler.copy_text_to_clipboard(true, jsonListView.currentIndex)
                }
                MenuItem {
                    text: "Copy JSON Path"
                    enabled: jsonListView.currentIndex >= 0
                    onTriggered: guiHandler.copy_path_to_clipboard(jsonListView.currentIndex)
                }
                MenuItem { text: "Paste"; enabled: false }
                MenuItem { text: "Select All"; enabled: false }
                MenuSeparator {}
                MenuItem {
                    text: "Find..."
                    onTriggered: searchField.forceActiveFocus()
                }
                MenuItem {
                    text: "Find Next"
                    enabled: searchField.text.trim().length > 0
                    onTriggered: guiHandler.next_search_result()
                }
                MenuItem {
                    text: "Find Previous"
                    enabled: searchField.text.trim().length > 0
                    onTriggered: guiHandler.previous_search_result()
                }
            }

            Menu {
                title: "View"

                MenuItem {
                    text: "Expand All"
                    enabled: false // Requires an expand-all operation in GuiHandler.
                }
                MenuItem {
                    text: "Expand One Level"
                    enabled: jsonListView.currentIndex >= 0
                    onTriggered: guiHandler.expand_json_node(jsonListView.currentIndex)
                }
                MenuSeparator {}
                MenuItem {
                    text: "Collapse All"
                    enabled: false // Requires a collapse-all operation in GuiHandler.
                }
                MenuItem {
                    text: "Collapse Current Node"
                    enabled: jsonListView.currentIndex >= 0
                    onTriggered: guiHandler.collapse_json_node(jsonListView.currentIndex)
                }
                MenuSeparator {}
                MenuItem { text: "Tree View"; checkable: true; checked: true; enabled: false }
                MenuItem { text: "Raw JSON View"; checkable: true; enabled: false }
                MenuSeparator {}
                MenuItem {
                    text: "Show JSONPath Bar"
                    checkable: true
                    checked: showJsonPathBar
                    onTriggered: showJsonPathBar = checked
                }
                MenuItem {
                    text: "Show Status Bar"
                    checkable: true
                    checked: showStatusBar
                    onTriggered: showStatusBar = checked
                }
                MenuItem { text: "Show Types"; checkable: true; enabled: false }
                MenuItem { text: "Word Wrap"; checkable: true; enabled: false }
                MenuSeparator {}
                MenuItem { text: "Refresh"; enabled: false }
                MenuSeparator {}
                MenuItem {
                    text: "Full Screen"
                    onTriggered: window.visibility === Window.FullScreen
                        ? window.showNormal()
                        : window.showFullScreen()
                }
            }

            Menu {
                title: "Help"

                MenuItem { text: "Documentation"; enabled: false }
                MenuItem { text: "Keyboard Shortcuts"; enabled: false }
                MenuSeparator {}
                MenuItem { text: "Report a Bug"; enabled: false }
                MenuItem { text: "Request a Feature"; enabled: false }
                MenuItem { text: "GitHub Repository"; enabled: false }
                MenuSeparator {}
                MenuItem { text: "Check for Updates"; enabled: false }
                MenuItem {
                    text: "About Spud"
                    onTriggered: aboutDialog.open()
                }
            }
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
                    id: caseInsensitiveButton

                    text: "Aa"
                    implicitWidth: 36
                    implicitHeight: 28
                    checkable: true

                    contentItem: Text {
                        text: caseInsensitiveButton.text
                        color: isDarkMode ? "#ffffff" : "#111111"
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }

                    background: Rectangle {
                        color: caseInsensitiveButton.checked
                            ? (isDarkMode ? "#094771" : "#007acc")
                            : (caseInsensitiveButton.hovered
                               ? (isDarkMode ? "#2a2d2e" : "#d0d0d0")
                               : "transparent")
                        radius: 3
                    }

                    onClicked: guiHandler.toggle_case_insensitive(checked)
                }

                ToolButton {
                    id: regexButton

                    text: ".*"
                    implicitWidth: 36
                    implicitHeight: 28
                    checkable: true

                    contentItem: Text {
                        text: regexButton.text
                        color: isDarkMode ? "#ffffff" : "#111111"
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }

                    background: Rectangle {
                        color: regexButton.checked
                            ? (isDarkMode ? "#094771" : "#007acc")
                            : (regexButton.hovered
                               ? (isDarkMode ? "#2a2d2e" : "#d0d0d0")
                               : "transparent")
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
                    selectByMouse: true

                    property bool hasSearched: false
                    property string lastSearchText: ""

                    background: Rectangle {
                        color: isDarkMode ? "#3c3c3c" : "#ffffff"
                        border.color: isDarkMode ? "transparent" : "#cccccc"
                        radius: 3
                    }

                    onTextChanged: {
                        if (text !== lastSearchText)
                            hasSearched = false
                    }

                    onAccepted: {
                        const query = text.trim()

                        if (query.length === 0)
                            return

                        if (!hasSearched || query !== lastSearchText) {
                            searchTimer.stop()

                            guiHandler.search_keyword(query)

                            lastSearchText = query
                            hasSearched = true

                            searchTimer.start()
                        } else {
                            guiHandler.next_search_result()
                        }
                    }
                }

                ToolButton {
                    text: "<"
                    implicitWidth: 32
                    implicitHeight: 28

                    ToolTip.visible: hovered
                    ToolTip.text: "Previous search result"

                    contentItem: Text {
                        text: parent.text
                        color: isDarkMode ? "#ffffff" : "#111111"
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }

                    background: Rectangle {
                        color: parent.hovered
                            ? (isDarkMode ? "#2a2d2e" : "#d0d0d0")
                            : "transparent"
                        radius: 3
                    }

                    onClicked: guiHandler.previous_search_result()
                }

                ToolButton {
                    text: ">"
                    implicitWidth: 32
                    implicitHeight: 28

                    ToolTip.visible: hovered
                    ToolTip.text: "Next search result"

                    contentItem: Text {
                        text: parent.text
                        color: isDarkMode ? "#ffffff" : "#111111"
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }

                    background: Rectangle {
                        color: parent.hovered
                            ? (isDarkMode ? "#2a2d2e" : "#d0d0d0")
                            : "transparent"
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
                    }

                    background: Rectangle {
                        color: parent.hovered
                            ? (isDarkMode ? "#2a2d2e" : "#d0d0d0")
                            : "transparent"
                        radius: 3
                    }

                    onClicked: isDarkMode = !isDarkMode
                }
            }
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
                clip: true

                Connections {
                    target: guiHandler

                    function onScrollToRow(row) {
                        if (row < 0 || row >= jsonListView.count)
                            return

                        jsonListView.currentIndex = row
                        jsonListView.positionViewAtIndex(
                            row, ListView.Contain
                        )
                    }

                    function onSearchPositionChanged(current, total) {
                        searchPosition.text = current + "/" + total
                    }

                    function onFileLoaded(fileSize, duration) {
                        console.log("ON FILE LOADED:", fileSize, duration)
                        fileSizeString = "Size: " + formatFileSize(fileSize)
                        loadTimeString = "Loaded in " + duration
                    }

                    function formatFileSize(bytes) {
                        if (bytes < 1024)
                            return bytes + " B"
                        if (bytes < 1024 * 1024)
                            return (bytes / 1024).toFixed(2) + " KB"
                        if (bytes < 1024 * 1024 * 1024)
                            return (bytes / (1024 * 1024)).toFixed(2) + " MB"
                        if (bytes < 1024 * 1024 * 1024 * 1024)
                            return (bytes / (1024 * 1024 * 1024)).toFixed(2) + " GB"

                        return (bytes / (1024 * 1024 * 1024 * 1024)).toFixed(2) + " TB"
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
                           : (isDarkMode
                              ? "transparent"
                              : (index % 2 === 0 ? "#ffffff" : "#f7fbff")))

                    // Row selection is handled separately from expansion.
                    TapHandler {
                        acceptedButtons: Qt.LeftButton | Qt.RightButton

                        onTapped: function(eventPoint, button) {
                            jsonListView.currentIndex = index
                            activeJsonPath = guiHandler.get_path(index)
                            selectedJson = displayLabel

                            if (button === Qt.RightButton)
                                rowContextMenu.popup()
                        }
                    }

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
                                text: hasChildren
                                    ? (expanded ? "▾" : "▸")
                                    : ""
                                color: isDarkMode ? "#858585" : "#555555"
                                font.pixelSize: 12
                            }

                            TapHandler {
                                enabled: hasChildren
                                acceptedButtons: Qt.LeftButton

                                onTapped: {
                                    if (expanded)
                                        guiHandler.collapse_json_node(index)
                                    else
                                        guiHandler.expand_json_node(index)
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

                    Menu {
                        id: rowContextMenu

                        MenuItem {
                            text: "Copy Key"
                            onTriggered:
                                guiHandler.copy_text_to_clipboard(false, index)
                        }

                        MenuItem {
                            text: "Copy Value"
                            onTriggered:
                                guiHandler.copy_text_to_clipboard(true, index)
                        }

                        MenuItem {
                            text: "Copy Path"
                            onTriggered:
                                guiHandler.copy_path_to_clipboard(index)
                        }
                    }
                }
            }
        }

        // JSONPath bar
        Rectangle {
            visible: showJsonPathBar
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
                elide: Text.ElideMiddle
                width: parent.width - 20
            }
        }

        // Status bar
        Rectangle {
            visible: showStatusBar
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

                Item {
                    Layout.fillWidth: true
                }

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
