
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

    // ============================================================================
    // ACTIONS (Defined at Window level so shortcuts work globally)
    // ============================================================================
    // File Actions
    Action {
        id: openFileAction
        text: "Open..."
        shortcut: StandardKey.Open
        onTriggered: fileDialog.open()
    }

    Action {
        id: exitAppAction
        text: "Exit"
        shortcut: StandardKey.Quit
        onTriggered: Qt.quit()
    }

    // Edit Actions
    Action {
        id: copyKeyAction
        text: "Copy Key"
        shortcut: "Ctrl+Shift+C"
        enabled: jsonListView.currentIndex >= 0
        onTriggered: guiHandler.copy_text_to_clipboard(false, jsonListView.currentIndex)
    }

    Action {
        id: copyValueAction
        text: "Copy Value"
        shortcut: StandardKey.Copy
        enabled: jsonListView.currentIndex >= 0 && !searchField.activeFocus
        onTriggered: guiHandler.copy_text_to_clipboard(true, jsonListView.currentIndex)
    }

    Action {
        id: copyPathAction
        text: "Copy JSON Path"
        shortcut: "Ctrl+Alt+C"
        enabled: jsonListView.currentIndex >= 0
        onTriggered: guiHandler.copy_path_to_clipboard(jsonListView.currentIndex)
    }

    Action {
        id: findAction
        text: "Find..."
        shortcut: StandardKey.Find
        onTriggered: searchField.forceActiveFocus()
    }

    Action {
        id: findNextAction
        text: "Find Next"
        shortcut: StandardKey.FindNext
        enabled: searchField.text.trim().length > 0
        onTriggered: guiHandler.next_search_result()
    }

    Action {
        id: findPrevAction
        text: "Find Previous"
        shortcut: StandardKey.FindPrevious
        enabled: searchField.text.trim().length > 0
        onTriggered: guiHandler.previous_search_result()
    }

    // View Actions
    Action {
        id: expandNodeAction
        text: "Expand One Level"
        shortcut: "Ctrl+Right"
        enabled: jsonListView.currentIndex >= 0
        onTriggered: guiHandler.expand_json_node(jsonListView.currentIndex)
    }

    Action {
        id: collapseNodeAction
        text: "Collapse Current Node"
        shortcut: "Ctrl+Left"
        enabled: jsonListView.currentIndex >= 0
        onTriggered: guiHandler.collapse_json_node(jsonListView.currentIndex)
    }

    Action {
        id: toggleJsonPathBarAction
        text: "Show JSONPath Bar"
        shortcut: "Ctrl+Shift+P"
        checkable: true
        checked: showJsonPathBar
        onTriggered: showJsonPathBar = checked
    }

    Action {
        id: toggleStatusBarAction
        text: "Show Status Bar"
        shortcut: "Ctrl+Shift+B"
        checkable: true
        checked: showStatusBar
        onTriggered: showStatusBar = checked
    }

    Action {
        id: fullScreenAction
        text: "Full Screen"
        shortcut: StandardKey.FullScreen
        onTriggered: window.visibility === Window.FullScreen
            ? window.showNormal()
            : window.showFullScreen()
    }

    // Help Actions
    Action {
        id: showShortcutsAction
        text: "Keyboard Shortcuts"
        shortcut: "F1"
        onTriggered: shortcutsDialog.open()
    }

    // Global Escape Handler
    Shortcut {
        sequence: StandardKey.Cancel
        onActivated: {
            if (searchField.activeFocus) {
                searchField.focus = false
                jsonListView.forceActiveFocus()
            } else if (window.visibility === Window.FullScreen) {
                window.showNormal()
            }
        }
    }

    // ============================================================================
    // DIALOGS & TIMERS
    // ============================================================================
    Dialog {
        id: shortcutsDialog
        title: "Keyboard Shortcuts"
        modal: true
        anchors.centerIn: parent
        width: 440
        standardButtons: Dialog.Close

        property var shortcutActions: [
            { category: "File", items: [openFileAction, exitAppAction] },
            { category: "Edit", items: [copyKeyAction, copyValueAction, copyPathAction, findAction, findNextAction, findPrevAction] },
            { category: "View", items: [expandNodeAction, collapseNodeAction, toggleJsonPathBarAction, toggleStatusBarAction, fullScreenAction] },
            { category: "Help", items: [showShortcutsAction] }
        ]

        function formatShortcut(seq) {
            if (typeof seq === "string") return seq
            if (seq === StandardKey.Open) return Qt.platform.os === "osx" ? "Cmd+O" : "Ctrl+O"
            if (seq === StandardKey.Quit) return Qt.platform.os === "osx" ? "Cmd+Q" : "Ctrl+Q"
            if (seq === StandardKey.Copy) return Qt.platform.os === "osx" ? "Cmd+C" : "Ctrl+C"
            if (seq === StandardKey.Find) return Qt.platform.os === "osx" ? "Cmd+F" : "Ctrl+F"
            if (seq === StandardKey.FindNext) return Qt.platform.os === "osx" ? "Cmd+G" : "F3"
            if (seq === StandardKey.FindPrevious) return Qt.platform.os === "osx" ? "Shift+Cmd+G" : "Shift+F3"
            if (seq === StandardKey.FullScreen) return Qt.platform.os === "osx" ? "Ctrl+Cmd+F" : "F11"
            return ""
        }

        contentItem: ColumnLayout {
            spacing: 12

            Repeater {
                model: shortcutsDialog.shortcutActions

                delegate: ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Label {
                        text: modelData.category
                        font.bold: true
                        opacity: 0.7
                        Layout.topMargin: index > 0 ? 6 : 0
                    }

                    Repeater {
                        model: modelData.items

                        delegate: RowLayout {
                            Layout.fillWidth: true
                            height: 26

                            Label {
                                text: modelData.text
                                Layout.fillWidth: true
                            }

                            Rectangle {
                                color: palette.midlight
                                radius: 4
                                implicitWidth: keyLabel.implicitWidth + 14
                                implicitHeight: keyLabel.implicitHeight + 6

                                Label {
                                    id: keyLabel
                                    anchors.centerIn: parent
                                    text: shortcutsDialog.formatShortcut(modelData.shortcut)
                                    font.family: "monospace"
                                    font.bold: true
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Dialog {
        id: aboutDialog
        title: "About Spud"
        modal: true
        anchors.centerIn: parent
        standardButtons: Dialog.Ok

        contentItem: Label {
            text: "An optimized JSON viewer"
            horizontalAlignment: Text.AlignHCenter
            padding: 16
        }
    }

    Dialog {
        id: errorDialog
        title: "Error"
        modal: true
        anchors.centerIn: parent
        width: Math.min(parent.width * 0.85, 460)
        standardButtons: Dialog.Ok

        property string errorMessage: "An unexpected error occurred."
        property string errorDetails: ""

        function showError(msg, details = "", customTitle = "Error") {
            title = customTitle
            errorMessage = msg
            errorDetails = details
            detailsArea.visible = false
            open()
        }

        contentItem: ColumnLayout {
            spacing: 12

            RowLayout {
                spacing: 12
                Layout.fillWidth: true

                Rectangle {
                    width: 32
                    height: 32
                    radius: 16
                    color: "#d32f2f"
                    Layout.alignment: Qt.AlignTop

                    Label {
                        text: "!"
                        color: "white"
                        font.bold: true
                        font.pixelSize: 18
                        anchors.centerIn: parent
                    }
                }

                Label {
                    text: errorDialog.errorMessage
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                    font.pixelSize: 14
                }
            }

            Label {
                visible: errorDialog.errorDetails.length > 0
                text: detailsArea.visible ? "Hide Details ▲" : "Show Details ▼"
                color: palette.link
                font.pixelSize: 12

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: detailsArea.visible = !detailsArea.visible
                }
            }

            ScrollView {
                id: detailsArea
                visible: false
                Layout.fillWidth: true
                Layout.preferredHeight: 110

                TextArea {
                    text: errorDialog.errorDetails
                    readOnly: true
                    selectByMouse: true
                    wrapMode: TextEdit.Wrap
                    font.family: "monospace"
                    font.pixelSize: 11
                }
            }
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

    // ============================================================================
    // HEADER & MENU BAR
    // ============================================================================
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
                MenuItem { action: openFileAction }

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
                MenuItem { action: exitAppAction }
            }

            Menu {
                title: "Edit"
                MenuItem { action: copyKeyAction }
                MenuItem { action: copyValueAction }
                MenuItem { action: copyPathAction }
                MenuItem { text: "Select All"; enabled: false }
                MenuSeparator {}
                MenuItem { action: findAction }
                MenuItem { action: findNextAction }
                MenuItem { action: findPrevAction }
            }

            Menu {
                title: "View"
                MenuItem {
                    text: "Expand All"
                    enabled: false // Requires an expand-all operation in GuiHandler.
                }
                MenuItem { action: expandNodeAction }
                MenuSeparator {}
                MenuItem {
                    text: "Collapse All"
                    enabled: false // Requires a collapse-all operation in GuiHandler.
                }
                MenuItem { action: collapseNodeAction }
                MenuSeparator {}
                MenuItem { text: "Tree View"; checkable: true; checked: true; enabled: false }
                MenuItem { text: "Raw JSON View"; checkable: true; enabled: false }
                MenuSeparator {}
                MenuItem { action: toggleJsonPathBarAction }
                MenuItem { action: toggleStatusBarAction }
                MenuItem { text: "Show Types"; checkable: true; enabled: false }
                MenuItem { text: "Word Wrap"; checkable: true; enabled: false }
                MenuSeparator {}
                MenuItem { text: "Refresh"; enabled: false }
                MenuSeparator {}
                MenuItem { action: fullScreenAction }
            }

            Menu {
                title: "Help"
                MenuItem { action: showShortcutsAction }
                MenuSeparator {}
                MenuItem {
                    text: "Report a Bug"
                    onTriggered: Qt.openUrlExternally("https://github.com/xD-saleem/spud/issues")
                }
                MenuItem {
                    text: "Request a Feature"
                    onTriggered: Qt.openUrlExternally("https://github.com/xD-saleem/spud/issues")
                }
                MenuItem {
                    text: "GitHub Repository"
                    onTriggered: Qt.openUrlExternally("https://github.com/xD-saleem/spud")
                }
                MenuSeparator {}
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

    // ============================================================================
    // MAIN CONTENT & STATUS BARS
    // ============================================================================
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

                    function onErrorLoaded(errMessage) {
                        errorDialog.showError(errMessage, errMessage, "Unable to open file")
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

