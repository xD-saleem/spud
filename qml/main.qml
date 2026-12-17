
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
    title: "Spud — JSON Explorer"

    property bool isDarkMode: false
    readonly property color surface: isDarkMode ? "#171a21" : "#ffffff"
    readonly property color canvas: isDarkMode ? "#11141a" : "#f4f6fa"
    readonly property color toolbarSurface: isDarkMode ? "#1b2029" : "#ffffff"
    readonly property color primaryText: isDarkMode ? "#e6eaf2" : "#202938"
    readonly property color secondaryText: isDarkMode ? "#9aa6b8" : "#748096"
    readonly property color subtleBorder: isDarkMode ? "#2a3240" : "#e5eaf1"
    readonly property color accent: isDarkMode ? "#83a9ff" : "#4263eb"
    color: canvas

    property string selectedJson: ""
    property string activeJsonPath: "$"
    property string fileSizeString: "SIZE  —"
    property string loadTimeString: "LOAD  —"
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
      nameFilters: [
          "JSON files (*.json)",
          "JSON Lines files (*.jsonl)",
          "Newline Delimited JSON files (*.ndjson)",
          "All files (*)"
      ]

      onAccepted: {
          console.log("Selected:", selectedFile)
          window.openJsonFile(selectedFile)
      }
    }

    Component.onCompleted: {
      const args = Application.arguments
      if (args.length > 1) {
          const selectedFile = args[1]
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
        id: navigateUpAction
        text: "Select Previous Row"
        shortcut: "Up"
        enabled: !searchField.activeFocus && jsonListView.count > 0
        onTriggered: {
            if (jsonListView.currentIndex < 0) {
                jsonListView.currentIndex = 0
            } else if (jsonListView.currentIndex > 0) {
                jsonListView.currentIndex--
            }

            if (jsonListView.currentIndex >= 0) {
                jsonListView.positionViewAtIndex(
                    jsonListView.currentIndex, ListView.Contain
                )
            }
        }
    }

    Action {
        id: navigateDownAction
        text: "Select Next Row"
        shortcut: "Down"
        enabled: !searchField.activeFocus && jsonListView.count > 0
        onTriggered: {
            if (jsonListView.currentIndex < jsonListView.count - 1) {
                jsonListView.currentIndex++
            } else if (jsonListView.currentIndex < 0) {
                jsonListView.currentIndex = 0
            }

            if (jsonListView.currentIndex >= 0) {
                jsonListView.positionViewAtIndex(
                    jsonListView.currentIndex, ListView.Contain
                )
            }
        }
    }

    Action {
        id: navigateRightAction
        text: "Expand Selected Node"
        shortcut: "Right"
        enabled: !searchField.activeFocus && jsonListView.currentIndex >= 0
        onTriggered: guiHandler.expand_json_node(jsonListView.currentIndex)
    }

    Action {
        id: navigateLeftAction
        text: "Collapse Selected Node"
        shortcut: "Left"
        enabled: !searchField.activeFocus && jsonListView.currentIndex >= 0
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
            { category: "Navigation", items: [navigateUpAction, navigateDownAction, navigateRightAction, navigateLeftAction] },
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
            height: 58
            padding: 0

            background: Rectangle {
                color: toolbarSurface
                border.color: subtleBorder
                border.width: 1
            }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 18
                anchors.rightMargin: 18
                spacing: 10

                RowLayout {
                    spacing: 9
                    Layout.rightMargin: 8

                    Rectangle {
                        width: 30
                        height: 30
                        radius: 9
                        color: accent
                        clip: true

                        Image {
                            anchors.centerIn: parent
                            width: 22
                            height: 22

                            source: "qrc:/images/spud-icon.png"
                            fillMode: Image.PreserveAspectFit
                            smooth: true
                            mipmap: true
                        }
                    }

                    ColumnLayout {
                        spacing: 0
                        Text {
                            text: "spud"
                            color: primaryText
                            font.pixelSize: 15
                            font.bold: true
                        }

                        Text {
                            text: "JSON EXPLORER"
                            color: secondaryText
                            font.pixelSize: 8
                            font.letterSpacing: 1.2
                        }
                    }
                }

                Rectangle {
                    Layout.preferredWidth: 1
                    Layout.preferredHeight: 28
                    color: subtleBorder
                }

                ToolButton {
                    id: caseInsensitiveButton
                    text: "Aa"
                    checkable: true
                    implicitWidth: 34
                    implicitHeight: 34
                    ToolTip.visible: hovered
                    ToolTip.text: "Case insensitive search"
                    contentItem: Text {
                        text: caseInsensitiveButton.text
                        color: caseInsensitiveButton.checked ? accent : secondaryText
                        font.pixelSize: 13
                        font.bold: true
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                    background: Rectangle {
                        radius: 8
                        color: caseInsensitiveButton.checked
                            ? (isDarkMode ? "#263653" : "#edf2ff")
                            : caseInsensitiveButton.hovered ? canvas : "transparent"
                    }
                    onClicked: guiHandler.toggle_case_insensitive(checked)
                }

                ToolButton {
                    id: regexButton
                    text: ".*"
                    checkable: true
                    implicitWidth: 34
                    implicitHeight: 34
                    ToolTip.visible: hovered
                    ToolTip.text: "Regular expression search"
                    contentItem: Text {
                        text: regexButton.text
                        color: regexButton.checked ? accent : secondaryText
                        font.pixelSize: 13
                        font.bold: true
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                    background: Rectangle {
                        radius: 8
                        color: regexButton.checked
                            ? (isDarkMode ? "#263653" : "#edf2ff")
                            : regexButton.hovered ? canvas : "transparent"
                    }
                }

                TextField {
                    id: searchField
                    Layout.fillWidth: true
                    Layout.maximumWidth: 760
                    implicitHeight: 36
                    placeholderText: "Search keys and values…"
                    color: primaryText
                    placeholderTextColor: secondaryText
                    selectByMouse: true
                    leftPadding: 13
                    rightPadding: 12
                    font.pixelSize: 13

                    property bool hasSearched: false
                    property string lastSearchText: ""

                    background: Rectangle {
                        color: isDarkMode ? "#111720" : "#f6f8fc"
                        border.color: searchField.activeFocus ? accent : subtleBorder
                        border.width: searchField.activeFocus ? 1.5 : 1
                        radius: 10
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
                    text: "‹"
                    implicitWidth: 32
                    implicitHeight: 34
                    ToolTip.visible: hovered
                    ToolTip.text: "Previous result"
                    contentItem: Text {
                        text: "‹"
                        color: secondaryText
                        font.pixelSize: 23
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                    background: Rectangle {
                        radius: 8
                        color: parent.hovered ? canvas : "transparent"
                    }
                    onClicked: guiHandler.previous_search_result()
                }

                ToolButton {
                    text: "›"
                    implicitWidth: 32
                    implicitHeight: 34
                    ToolTip.visible: hovered
                    ToolTip.text: "Next result"
                    contentItem: Text {
                        text: "›"
                        color: secondaryText
                        font.pixelSize: 23
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                    background: Rectangle {
                        radius: 8
                        color: parent.hovered ? canvas : "transparent"
                    }
                    onClicked: guiHandler.next_search_result()
                }

                Rectangle {
                    Layout.preferredWidth: 66
                    Layout.preferredHeight: 28
                    radius: 8
                    color: isDarkMode ? "#252d3a" : "#f0f3f8"
                    Text {
                        id: searchPosition
                        anchors.centerIn: parent
                        text: "0/0"
                        color: secondaryText
                        font.pixelSize: 11
                        font.family: "monospace"
                    }
                }

                ToolButton {
                    implicitWidth: 36
                    implicitHeight: 36
                    text: isDarkMode ? "☀" : "☾"
                    ToolTip.visible: hovered
                    ToolTip.text: "Switch to " + (isDarkMode ? "light" : "dark") + " theme"
                    contentItem: Text {
                        text: parent.text
                        color: primaryText
                        font.pixelSize: 19
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                    background: Rectangle {
                        radius: 9
                        color: parent.hovered ? canvas : "transparent"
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
            color: canvas

            ListView {
                id: jsonListView

                anchors.fill: parent
                model: guiHandler
                currentIndex: -1
                boundsBehavior: Flickable.StopAtBounds
                clip: true

                onCurrentIndexChanged: {
                    if (currentIndex >= 0 && currentIndex < count) {
                        activeJsonPath = guiHandler.get_path(currentIndex)
                    }
                }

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
                        fileSizeString = "SIZE  " + formatFileSize(fileSize)
                        loadTimeString = "LOADED IN  " + duration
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
                    height: 30
                    color: ListView.isCurrentItem
                        ? (isDarkMode ? "#202d43" : "#edf2ff")
                        : (searchHit
                           ? (isDarkMode ? "#3b3420" : "#fff6d9")
                           : "transparent")

                    Rectangle {
                        width: 3
                        height: parent.height - 8
                        radius: 2
                        anchors.left: parent.left
                        anchors.leftMargin: 2
                        anchors.verticalCenter: parent.verticalCenter
                        color: ListView.isCurrentItem ? accent : "transparent"
                    }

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
                        anchors.leftMargin: 8
                        anchors.rightMargin: 12
                        spacing: 0

                        Text {
                            Layout.preferredWidth: 42
                            Layout.fillHeight: true
                            text: (index + 1).toLocaleString(Qt.locale(), 'f', 0)
                            color: ListView.isCurrentItem
                                ? accent
                                : (isDarkMode ? "#657187" : "#a0aabd")
                            font.family: "monospace"
                            font.pixelSize: 11
                            font.weight: ListView.isCurrentItem ? Font.DemiBold : Font.Normal
                            horizontalAlignment: Text.AlignRight
                            verticalAlignment: Text.AlignVCenter
                        }

                        Rectangle {
                            Layout.preferredWidth: 1
                            Layout.fillHeight: true
                            Layout.leftMargin: 12
                            Layout.rightMargin: 12
                            color: isDarkMode ? "#2a3240" : "#e9edf3"
                        }

                        Item {
                            Layout.preferredWidth: depth * 19
                            Layout.fillHeight: true
                            Repeater {
                                model: depth
                                delegate: Rectangle {
                                    required property int index
                                    x: index * 19 + 8
                                    width: 1
                                    height: parent.height
                                    color: isDarkMode ? "#303949" : "#e8edf4"
                                }
                            }
                        }

                        Item {
                            Layout.preferredWidth: 22
                            Layout.fillHeight: true
                            Rectangle {
                                anchors.centerIn: parent
                                width: 17
                                height: 17
                                radius: 5
                                visible: hasChildren
                                color: expandArea.containsMouse
                                    ? (isDarkMode ? "#35445c" : "#e3eaff")
                                    : "transparent"
                                Text {
                                    anchors.centerIn: parent
                                    text: expanded ? "−" : "+"
                                    color: secondaryText
                                    font.pixelSize: 13
                                    font.bold: true
                                }
                            }
                            MouseArea {
                                id: expandArea
                                anchors.fill: parent
                                hoverEnabled: true
                                enabled: hasChildren
                                onClicked: {
                                    jsonListView.currentIndex = index
                                    activeJsonPath = guiHandler.get_path(index)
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
                            font.family: "monospace"
                            font.pixelSize: 13
                            color: primaryText
                            elide: Text.ElideRight
                            verticalAlignment: Text.AlignVCenter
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

        // JSONPath bar
        Rectangle {
            visible: showJsonPathBar
            Layout.fillWidth: true
            height: 34
            color: toolbarSurface
            border.color: subtleBorder
            border.width: 1

            Text {
                anchors.left: parent.left
                anchors.leftMargin: 16
                anchors.verticalCenter: parent.verticalCenter

                text: "PATH  " + activeJsonPath
                color: accent
                font.family: "monospace"
                font.pixelSize: 11
                elide: Text.ElideMiddle
                width: parent.width - 20
            }
        }

        // Status bar
        Rectangle {
            visible: showStatusBar
            Layout.fillWidth: true
            height: 32
            color: toolbarSurface
            border.color: subtleBorder
            border.width: 1

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 16
                anchors.rightMargin: 16

                Text {
                    text: fileSizeString
                    color: secondaryText
                    font.pixelSize: 11
                    verticalAlignment: Text.AlignVCenter
                }

                Item {
                    Layout.fillWidth: true
                }

                Text {
                    text: loadTimeString
                    color: secondaryText
                    font.pixelSize: 11
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }
    }
}

