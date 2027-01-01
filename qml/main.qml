pragma ComponentBehavior: Bound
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
    minimumWidth: 760
    minimumHeight: 420
    title: "Spud — JSON Explorer"

    property bool dark: true
    readonly property color surface: dark ? "#171a21" : "#ffffff"
    readonly property color canvas: dark ? "#11141a" : "#f4f6fa"
    readonly property color toolbar: dark ? "#1b2029" : "#ffffff"
    readonly property color foreground: dark ? "#e6eaf2" : "#202938"
    readonly property color muted: dark ? "#9aa6b8" : "#748096"
    readonly property color borderColor: dark ? "#2a3240" : "#e5eaf1"
    readonly property color accent: dark ? "#83a9ff" : "#4263eb"
    readonly property color selectedColor: dark ? "#263653" : "#eaf0ff"
    readonly property color hoverColor: dark ? "#222936" : "#f0f3f8"
    color: canvas
    palette.window: toolbar
    palette.windowText: foreground
    palette.base: surface
    palette.text: foreground
    palette.button: toolbar
    palette.buttonText: foreground
    palette.highlight: selectedColor
    palette.highlightedText: accent
    palette.mid: borderColor

    property int mode: 0
    property bool showPath: true
    property bool showStatus: true
    property real topRow: 0
    property real totalRows: 0
    property int pageRows: 1
    property string currentPath: "$"
    property string statusText: "SIZE —  ·  LOAD —"
    property string hitLabel: "0/0"
    property string fileName: "No file"
    property string message: ""
    property string columnText: "Byte col 1"
    property bool documentOpen: false

    readonly property var modeLabels: ["Tree", "Text", "Raw"]

    property var recentFiles: []
    property bool working: false

    GuiHandler {
        id: handler
    }

    Connections {
        target: handler
        function onViewportChanged(top, total, selected, path, status, searchLabel, filename, detail, column, busy) {
            topRow = top
            totalRows = total
            rows.currentIndex = selected
            currentPath = path
            statusText = status
            hitLabel = searchLabel
            fileName = filename
            message = detail
            columnText = column
            working = busy
        }
        function onErrorLoaded(error) {
            errorMessage.text = error
            errorDialog.open()
        }
    }

    Timer {
        interval: 25
        repeat: true
        running: working
        onTriggered: handler.poll()
    }

    Timer {
        id: resizeTimer
        interval: 0
        repeat: false
        onTriggered: {
            pageRows = Math.max(1, Math.floor(viewport.height / 28))
            handler.set_viewport(pageRows, Math.max(16, Math.floor((viewport.width - 110) / 8.5)))
        }
    }

    function focusTree() { viewport.forceActiveFocus() }

    function openFile(path) {
        const url = path.toString()
        if (handler.load_file(url)) {
            documentOpen = true
            recentFiles = JSON.parse(handler.recent_files())
            search.clear()
            jump.clear()
            focusTree()
        }
    }

    function closeFile() {
        handler.close_file()
        documentOpen = false
        search.clear()
        jump.clear()
        focusTree()
    }

    function fileLabel(path) {
        let name = path.toString().split(/[\\/]/).pop()
        try { return decodeURIComponent(name) } catch (e) { return name }
    }

    function switchView(index) {
        mode = index
        handler.switch_view(index)
        focusTree()
    }

    function find() {
        handler.search_keyword(search.text)
        focusTree()
    }

    function goToRow() {
        handler.jump_to_row(jump.text)
        focusTree()
    }

    function toggleTheme() {
        dark = !dark
        handler.set_dark(dark)
        focusTree()
    }

    function toggleFullScreen() {
        if (visibility === Window.FullScreen) showNormal()
        else showFullScreen()
    }

    Component.onCompleted: {
        recentFiles = JSON.parse(handler.recent_files())
        handler.set_dark(dark)
        resizeTimer.start()
        // Command-line opening works independently of Qt's file dialog.
        const args = Application.arguments
        if (args.length > 1) openFile(args[1])
        else focusTree()
    }

    FileDialog {
        id: picker
        title: "Open JSON or JSONL"
        fileMode: FileDialog.OpenFile
        nameFilters: ["JSON files (*.json *.jsonl *.ndjson)", "All files (*)"]
        onAccepted: openFile(selectedFile)
    }

    // Small, flat controls use the uploaded application's exact palette.
    component FlatButton: Button {
        id: control
        implicitHeight: 27
        implicitWidth: Math.max(30, contentItem.implicitWidth + 16)
        leftPadding: 8
        rightPadding: 8
        topPadding: 2
        bottomPadding: 2
        font.pixelSize: 12
        hoverEnabled: true
        focusPolicy: Qt.TabFocus
        contentItem: Text {
            text: control.text
            color: control.enabled ? (control.checked ? window.accent : window.foreground) : window.muted
            font: control.font
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
        }
        background: Rectangle {
            radius: 5
            color: control.checked ? window.selectedColor :
                   control.down || control.hovered ? window.hoverColor : "transparent"
        }
    }

    component Field: TextField {
        id: field
        implicitHeight: 32
        font.pixelSize: 13
        color: window.foreground
        placeholderTextColor: window.muted
        selectByMouse: true
        leftPadding: 9
        rightPadding: 9
        background: Rectangle {
            radius: 6
            color: window.surface
            border.color: field.activeFocus ? window.accent : window.borderColor
        }
    }

    component SeparatorLine: Rectangle {
        color: window.borderColor
        Layout.fillWidth: true
        Layout.preferredHeight: 1
    }

    component MenuEntry: MenuItem {
        id: entry
        implicitHeight: 30
        font.pixelSize: 12
        contentItem: RowLayout {
            spacing: 8
            Text {
                text: (entry.checkable ? (entry.checked ? "✓  " : "    ") : "") + entry.text
                color: entry.enabled ? window.foreground : window.muted
                font.pixelSize: 12
                Layout.fillWidth: true
                elide: Text.ElideRight
            }
            Text {
                text: entry.action && entry.action.shortcut ? entry.action.shortcut.toString() : ""
                color: window.muted
                font.pixelSize: 11
                visible: text.length > 0
            }
        }
        background: Rectangle {
            radius: 4
            color: entry.highlighted ? window.hoverColor : "transparent"
        }
    }

    component SpudMenu: Menu {
        width: 270
        padding: 4
        background: Rectangle {
            color: window.toolbar
            border.color: window.borderColor
            radius: 5
        }
        delegate: MenuEntry {}
    }

    Action { id: openAction; text: "Open…"; shortcut: "Ctrl+O"; onTriggered: picker.open() }
    Action { id: closeAction; text: "Close file"; shortcut: "Ctrl+W"; onTriggered: closeFile() }
    Action { id: exitAction; text: "Exit"; shortcut: "Ctrl+Q"; onTriggered: Qt.quit() }
    Action { id: findAction; text: "Find…"; shortcut: "Ctrl+F"; onTriggered: search.forceActiveFocus() }
    Action { id: nextAction; text: "Find next"; shortcut: "F3"; onTriggered: handler.next_hit(1) }
    Action { id: previousAction; text: "Find previous"; shortcut: "Shift+F3"; onTriggered: handler.next_hit(-1) }
    Action { id: copyValueAction; text: mode === 0 ? "Copy value" : "Copy text row"; shortcut: "Ctrl+C"; enabled: !search.activeFocus && !jump.activeFocus; onTriggered: handler.copy_selected("value") }
    Action { id: copyKeyAction; text: "Copy key"; shortcut: "Ctrl+Shift+C"; enabled: mode === 0 && !search.activeFocus && !jump.activeFocus; onTriggered: handler.copy_selected("key") }
    Action { id: copyPathAction; text: mode === 0 ? "Copy JSON path" : "Copy location"; shortcut: "Ctrl+Alt+C"; enabled: !search.activeFocus && !jump.activeFocus; onTriggered: handler.copy_selected("path") }
    Action { id: expandAction; text: "Expand"; shortcut: "Ctrl+Right"; enabled: mode === 0 && !search.activeFocus && !jump.activeFocus; onTriggered: handler.expand_selected(true) }
    Action { id: collapseAction; text: "Collapse"; shortcut: "Ctrl+Left"; enabled: mode === 0 && !search.activeFocus && !jump.activeFocus; onTriggered: handler.expand_selected(false) }
    Action { id: pathAction; text: "Path bar"; shortcut: "Ctrl+Shift+P"; checkable: true; checked: showPath; onTriggered: showPath = checked }
    Action { id: statusAction; text: "Status bar"; shortcut: "Ctrl+Shift+B"; checkable: true; checked: showStatus; onTriggered: showStatus = checked }
    Action { id: fullscreenAction; text: "Full screen"; shortcut: "F11"; onTriggered: toggleFullScreen() }
    Action { id: shortcutsAction; text: "Keyboard Shortcuts"; shortcut: "F1"; onTriggered: shortcutsDialog.open() }
    Shortcut { sequence: "Escape"; onActivated: {
        if (search.activeFocus || jump.activeFocus) focusTree()
        else if (window.visibility === Window.FullScreen) window.showNormal()
    } }

    header: Column {
        spacing: 0

        MenuBar {
            id: menuBar
            width: parent.width
            height: 30
            padding: 4
            spacing: 4
            background: Rectangle {
                color: window.toolbar
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: window.borderColor }
            }
            delegate: MenuBarItem {
                id: menuItem
                implicitWidth: label.implicitWidth + 16
                implicitHeight: 25
                contentItem: Text {
                    id: label
                    text: menuItem.text
                    color: window.foreground
                    font.pixelSize: 12
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
                background: Rectangle {
                    radius: 5
                    color: menuItem.highlighted ? window.selectedColor : menuItem.hovered ? window.hoverColor : "transparent"
                }
            }

            SpudMenu {
                id: fileMenu
                title: "File"
                MenuEntry { action: openAction }
                MenuEntry { action: closeAction }
                MenuSeparator {}
                MenuEntry { text: "Recent files"; enabled: false }
                Instantiator {
                    model: window.recentFiles
                    delegate: MenuEntry {
                        required property string modelData
                        text: fileLabel(modelData)
                        onTriggered: openFile(modelData)
                    }
                    onObjectAdded: (index, object) => fileMenu.insertItem(index + 4, object)
                    onObjectRemoved: (index, object) => fileMenu.removeItem(object)
                }
                MenuEntry { text: "No recent files"; enabled: false; visible: window.recentFiles.length === 0 }
                MenuEntry { text: "Clear recent files"; visible: window.recentFiles.length > 0; onTriggered: { handler.clear_recent(); window.recentFiles = JSON.parse(handler.recent_files()) } }
                MenuSeparator {}
                MenuEntry { action: exitAction }
            }
            SpudMenu {
                title: "Edit"
                MenuEntry { action: copyKeyAction; visible: mode === 0 }
                MenuEntry { action: copyValueAction }
                MenuEntry { action: copyPathAction }
                MenuSeparator {}
                MenuEntry { action: findAction }
                MenuEntry { action: nextAction }
                MenuEntry { action: previousAction }
            }
            SpudMenu {
                title: "View"
                MenuEntry { text: "Tree"; checkable: true; checked: mode === 0; onTriggered: switchView(0) }
                MenuEntry { text: "Text (formatted)"; checkable: true; checked: mode === 1; onTriggered: switchView(1) }
                MenuEntry { text: "Raw source"; checkable: true; checked: mode === 2; onTriggered: switchView(2) }
                MenuSeparator { visible: mode === 0 }
                MenuEntry { action: expandAction; visible: mode === 0 }
                MenuEntry { action: collapseAction; visible: mode === 0 }
                MenuEntry { text: "Collapse all"; visible: mode === 0; onTriggered: handler.collapse_all() }
                MenuSeparator {}
                MenuEntry { action: pathAction }
                MenuEntry { action: statusAction }
                MenuEntry { action: fullscreenAction }
            }
            SpudMenu {
                title: "Help"
                MenuEntry { action: shortcutsAction }
                MenuSeparator {}
                MenuEntry { text: "Report a Bug"; onTriggered: Qt.openUrlExternally("https://github.com/xD-saleem/spud/issues") }
                MenuEntry { text: "Request a Feature"; onTriggered: Qt.openUrlExternally("https://github.com/xD-saleem/spud/issues") }
                MenuEntry { text: "GitHub Repository"; onTriggered: Qt.openUrlExternally("https://github.com/xD-saleem/spud") }
                MenuSeparator {}
                MenuEntry { text: "About Spud"; onTriggered: aboutDialog.open() }
            }
        }

        Rectangle {
            width: parent.width
            height: 60
            color: toolbar
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: borderColor }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 16
                anchors.rightMargin: 16
                spacing: 12

                RowLayout {
                    spacing: 8
                    Rectangle {
                        Layout.preferredWidth: 32
                        Layout.preferredHeight: 32
                        radius: 8
                        color: accent
                        Image {
                            anchors.centerIn: parent
                            width: 24
                            height: 24
                            fillMode: Image.PreserveAspectFit
                            source: "qrc:/images/spud-icon.png"
                            smooth: true
                        }
                    }
                    ColumnLayout {
                        spacing: 0
                        Text { text: "spud"; font.pixelSize: 15; font.bold: true; color: foreground }
                        Text { text: "JSON EXPLORER"; font.pixelSize: 9; color: muted }
                    }
                }

                FlatButton { text: "Open…"; onClicked: picker.open() }

                FlatButton {
                    id: modeButton
                    text: modeLabels[mode] + "  ▾"
                    Layout.preferredWidth: 88
                    checked: true
                    onClicked: modeMenu.open()
                    SpudMenu {
                        id: modeMenu
                        y: modeButton.height + 4
                        width: 176
                        MenuEntry { text: "Tree"; checkable: true; checked: mode === 0; onTriggered: switchView(0) }
                        MenuEntry { text: "Text (formatted)"; checkable: true; checked: mode === 1; onTriggered: switchView(1) }
                        MenuEntry { text: "Raw source"; checkable: true; checked: mode === 2; onTriggered: switchView(2) }
                    }
                }

                Rectangle { Layout.preferredWidth: 1; Layout.preferredHeight: 28; color: borderColor }

                FlatButton {
                    text: "Aa"
                    checkable: true
                    ToolTip.text: "Case insensitive search"
                    ToolTip.visible: hovered
                    onToggled: handler.toggle_case_insensitive(checked)
                }
                Field {
                    id: search
                    Layout.fillWidth: true
                    Layout.minimumWidth: 80
                    placeholderText: "Search keys and values…"
                    onAccepted: find()
                }
                FlatButton { text: "Find"; onClicked: find() }
                FlatButton { text: "‹"; ToolTip.text: "Previous result"; ToolTip.visible: hovered; onClicked: handler.next_hit(-1) }
                FlatButton { text: "›"; ToolTip.text: "Next result"; ToolTip.visible: hovered; onClicked: handler.next_hit(1) }

                Rectangle {
                    Layout.preferredHeight: 25
                    Layout.preferredWidth: Math.max(42, hitText.implicitWidth + 16)
                    radius: 5
                    color: hoverColor
                    Text { id: hitText; anchors.centerIn: parent; text: hitLabel; font.pixelSize: 11; color: foreground }
                }
                FlatButton { text: dark ? "☀" : "☾"; ToolTip.text: "Switch theme"; ToolTip.visible: hovered; onClicked: toggleTheme() }
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            FocusScope {
                id: viewport
                Layout.fillWidth: true
                Layout.fillHeight: true
                focus: true
                clip: true
                onWidthChanged: resizeTimer.restart()
                onHeightChanged: resizeTimer.restart()

                Keys.onPressed: event => {
                    if (event.key === Qt.Key_Up) handler.select_step(-1)
                    else if (event.key === Qt.Key_Down) handler.select_step(1)
                    else if (event.key === Qt.Key_Left) handler.expand_selected(false)
                    else if (event.key === Qt.Key_Right) handler.expand_selected(true)
                    else if (event.key === Qt.Key_PageUp) handler.scroll_rows(-pageRows)
                    else if (event.key === Qt.Key_PageDown) handler.scroll_rows(pageRows)
                    else if (event.key === Qt.Key_Home) handler.select_boundary(false)
                    else if (event.key === Qt.Key_End) handler.select_boundary(true)
                    else return
                    event.accepted = true
                }

                Rectangle { anchors.fill: parent; color: surface }

                ListView {
                    id: rows
                    anchors.fill: parent
                    model: handler
                    interactive: false
                    keyNavigationEnabled: false
                    currentIndex: -1
                    boundsBehavior: Flickable.StopAtBounds
                    clip: true
                    // Each model index is local to this page. The Rust session
                    // retains global u64 row ordinals and expansion paths.
                    delegate: Rectangle {
                        id: row
                        required property int index
                        required property string rowNumber
                        required property string displayLabel
                        required property string highlightedLabel
                        required property bool hasChildren
                        required property bool expanded
                        required property int depth
                        required property bool searchHit

                        width: rows.width
                        height: 28
                        readonly property bool chosen: ListView.isCurrentItem
                        color: chosen ? selectedColor : searchHit ? (dark ? "#3b3420" : "#fff6d9") : rowMouse.containsMouse ? hoverColor : surface

                        Rectangle { width: 3; height: parent.height; color: row.chosen ? accent : surface }
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 3
                            spacing: 0
                            Item {
                                Layout.preferredWidth: 79
                                Layout.fillHeight: true
                                Text {
                                    anchors.fill: parent
                                    anchors.rightMargin: 12
                                    text: rowNumber
                                    horizontalAlignment: Text.AlignRight
                                    verticalAlignment: Text.AlignVCenter
                                    font.family: "monospace"
                                    font.pixelSize: 11
                                    color: muted
                                    elide: Text.ElideLeft
                                }
                                Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: borderColor }
                            }
                            Item {
                                Layout.preferredWidth: (mode === 0 ? depth * 18 + 8 : 8)
                                Layout.fillHeight: true
                            }
                            Item {
                                visible: mode === 0
                                Layout.preferredWidth: 22
                                Layout.fillHeight: true
                                Text {
                                    visible: hasChildren
                                    anchors.centerIn: parent
                                    text: expanded ? "▾" : "▸"
                                    color: muted
                                    font.pixelSize: 13
                                }
                            }
                            Item {
                                Layout.fillHeight: true
                                Layout.fillWidth: true
                                clip: true
                                Text {
                                    anchors.fill: parent
                                    text: highlightedLabel
                                    textFormat: Text.RichText
                                    font.family: "monospace"
                                    font.pixelSize: 13
                                    wrapMode: Text.NoWrap
                                    verticalAlignment: Text.AlignVCenter
                                    color: foreground
                                }
                            }
                        }
                        MouseArea {
                            id: rowMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            onClicked: mouse => {
                                focusTree()
                                const arrowStart = 82 + depth * 18 + 8
                                if (mouse.button === Qt.LeftButton && hasChildren && mouse.x >= arrowStart && mouse.x < arrowStart + 22)
                                    handler.expand_local(index, !expanded)
                                else {
                                    handler.select_local(index)
                                    if (mouse.button === Qt.RightButton) rowMenu.popup()
                                }
                            }
                        }
                    }
                }

                SpudMenu {
                    id: rowMenu
                    MenuEntry { text: "Copy key"; visible: mode === 0; onTriggered: handler.copy_selected("key") }
                    MenuEntry { text: mode === 0 ? "Copy value" : "Copy text row"; onTriggered: handler.copy_selected("value") }
                    MenuEntry { text: mode === 0 ? "Copy JSON path" : "Copy location"; onTriggered: handler.copy_selected("path") }
                }

                Text {
                    anchors.centerIn: parent
                    visible: rows.count === 0
                    text: !documentOpen ? "Drop a JSON, JSONL or NDJSON file here, or click Open…"
                        : statusText.indexOf("INDEX ") >= 0 ? (mode === 1 ? "Preparing formatted text… Raw and Tree are available while indexing." : "Indexing file…")
                        : totalRows > 0 ? "Waiting for indexed rows…" : mode === 0 ? "No visible JSON values" : "No indexed text"
                    color: muted
                    font.pixelSize: 13
                    width: Math.min(implicitWidth, parent.width - 24)
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                }

                WheelHandler {
                    acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                    property real remainder: 0
                    onWheel: event => {
                        remainder -= event.pixelDelta.y !== 0 ? event.pixelDelta.y : event.angleDelta.y / 120 * 84
                        let n = remainder < 0 ? Math.ceil(remainder / 28) : Math.floor(remainder / 28)
                        if (n !== 0) {
                            handler.scroll_rows(n)
                            remainder -= n * 28
                        }
                        event.accepted = true
                    }
                }

                DropArea {
                    anchors.fill: parent
                    onDropped: drop => {
                        if (drop.hasUrls && drop.urls.length === 1 && drop.urls[0].toString().startsWith("file:")) {
                            openFile(drop.urls[0])
                            drop.acceptProposedAction()
                        } else {
                            message = "Drop one local JSON, JSONL or NDJSON file at a time."
                        }
                    }
                    Rectangle {
                        anchors.fill: parent
                        color: "transparent"
                        border.color: accent
                        border.width: 2
                        visible: parent.containsDrag
                    }
                }
            }

            Rectangle {
                id: scrollTrack
                Layout.preferredWidth: 13
                Layout.fillHeight: true
                color: canvas
                Rectangle { width: 1; height: parent.height; color: borderColor }
                readonly property real maxTop: Math.max(0, totalRows - pageRows)
                readonly property real thumbHeight: totalRows === 0 ? height : Math.min(height, Math.max(20, height * pageRows / totalRows))
                readonly property real travel: Math.max(0, height - thumbHeight)
                Rectangle {
                    x: 2
                    y: scrollTrack.maxTop > 0 ? scrollTrack.travel * topRow / scrollTrack.maxTop : 0
                    width: 8
                    height: scrollTrack.thumbHeight
                    color: muted
                    radius: 4
                }
                MouseArea {
                    anchors.fill: parent
                    function move(y) {
                        if (scrollTrack.travel > 0) handler.scroll_fraction((y - scrollTrack.thumbHeight / 2) / scrollTrack.travel)
                    }
                    onPressed: mouse => move(mouse.y)
                    onPositionChanged: mouse => { if (pressed) move(mouse.y) }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 40
            color: toolbar
            Rectangle { width: parent.width; height: 1; color: borderColor }
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 12
                anchors.rightMargin: 12
                spacing: 8
                Text {
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    elide: Text.ElideRight
                    font.pixelSize: 11
                    color: muted
                    text: fileName + "   ·   " + (totalRows === 0 ? 0 : topRow + 1) + "–" + Math.min(topRow + pageRows, totalRows) + " of " + totalRows
                }
                FlatButton { text: "⇤"; onClicked: handler.scroll_fraction(0) }
                FlatButton { text: "Page ↑"; onClicked: handler.scroll_rows(-pageRows) }
                FlatButton { text: "Page ↓"; onClicked: handler.scroll_rows(pageRows) }
                FlatButton { text: "⇥"; onClicked: handler.scroll_fraction(1) }
                Field { id: jump; Layout.preferredWidth: 125; placeholderText: "Go to row…"; inputMethodHints: Qt.ImhDigitsOnly; onAccepted: goToRow() }
                FlatButton { text: "Go"; onClicked: goToRow() }
                FlatButton { visible: mode !== 0; text: "Col 1"; onClicked: handler.reset_column() }
                FlatButton { visible: mode !== 0; text: "←"; onClicked: handler.pan_text(-1) }
                Text { visible: mode !== 0; text: columnText; color: foreground; font.pixelSize: 11 }
                FlatButton { visible: mode !== 0; text: "→"; onClicked: handler.pan_text(1) }
            }
        }

        Rectangle {
            visible: showPath
            Layout.fillWidth: true
            Layout.preferredHeight: 34
            color: toolbar
            Rectangle { width: parent.width; height: 1; color: borderColor }
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 16
                anchors.rightMargin: 16
                spacing: 12
                Text { text: mode === 0 ? "PATH" : "LOCATION"; color: muted; font.pixelSize: 11 }
                Text {
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    text: currentPath
                    color: accent
                    font.pixelSize: 12
                    font.family: "monospace"
                    elide: Text.ElideRight
                }
                FlatButton { text: "Copy"; onClicked: handler.copy_selected("path") }
            }
        }

        Rectangle {
            visible: showStatus
            Layout.fillWidth: true
            Layout.preferredHeight: 32
            color: toolbar
            Rectangle { width: parent.width; height: 1; color: borderColor }
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 16
                anchors.rightMargin: 16
                Text { text: statusText; color: muted; font.pixelSize: 11; elide: Text.ElideRight; Layout.fillWidth: true }
                Text { text: message; color: muted; font.pixelSize: 11; elide: Text.ElideRight; Layout.maximumWidth: window.width * 0.45 }
            }
        }
    }

    component SpudDialog: Dialog {
        anchors.centerIn: Overlay.overlay
        modal: true
        focus: true
        padding: 16
        background: Rectangle { color: toolbar; border.color: borderColor; radius: 8 }
        onClosed: focusTree()
    }

    SpudDialog {
        id: shortcutsDialog
        title: "Keyboard Shortcuts"
        width: Math.min(window.width - 32, 480)
        height: Math.min(window.height - 32, 650)
        standardButtons: Dialog.Close
        contentItem: ScrollView {
            clip: true
            ColumnLayout {
                width: shortcutsDialog.availableWidth
                spacing: 8
                Repeater {
                    model: [
                        ["File", [["Open file", "Ctrl+O"], ["Close file", "Ctrl+W"], ["Exit", "Ctrl+Q"]]],
                        ["Edit", [["Copy key (Tree)", "Ctrl+Shift+C"], ["Copy value / text row", "Ctrl+C"], ["Copy JSON path / location", "Ctrl+Alt+C"], ["Find", "Ctrl+F"], ["Find next", "F3"], ["Find previous", "Shift+F3"]]],
                        ["Navigation", [["Select previous / next row", "↑ / ↓"], ["Collapse / expand or pan", "← / →"], ["Scroll a page", "Page Up / Down"], ["First / last row", "Home / End"]]],
                        ["View", [["Collapse / expand node", "Ctrl+← / →"], ["Toggle path bar", "Ctrl+Shift+P"], ["Toggle status bar", "Ctrl+Shift+B"], ["Full screen", "F11"], ["Show shortcuts", "F1"]]]
                    ]
                    delegate: ColumnLayout {
                        id: group
                        required property var modelData
                        Layout.fillWidth: true
                        spacing: 8
                        Text { text: group.modelData[0]; color: accent; font.bold: true; font.pixelSize: 13 }
                        Repeater {
                            model: group.modelData[1]
                            delegate: RowLayout {
                                required property var modelData
                                Layout.fillWidth: true
                                Text { text: modelData[0]; color: foreground; font.pixelSize: 12; Layout.fillWidth: true }
                                Text { text: modelData[1]; color: muted; font.pixelSize: 12 }
                            }
                        }
                        SeparatorLine {}
                    }
                }
            }
        }
    }

    SpudDialog {
        id: aboutDialog
        title: "About Spud"
        width: Math.min(window.width - 32, 420)
        standardButtons: Dialog.Close
        contentItem: ColumnLayout {
            spacing: 14
            Image { source: "qrc:/images/spud-icon.png"; Layout.preferredWidth: 56; Layout.preferredHeight: 56; Layout.alignment: Qt.AlignHCenter; fillMode: Image.PreserveAspectFit }
            Text { text: "Spud"; color: foreground; font.pixelSize: 22; font.bold: true; Layout.alignment: Qt.AlignHCenter }
            Text { text: "A fast JSON, JSONL and NDJSON viewer"; color: muted; font.pixelSize: 13; Layout.alignment: Qt.AlignHCenter }
            Text { text: "Rust + Qt/QML"; color: muted; Layout.alignment: Qt.AlignHCenter }
            FlatButton { text: "GitHub Repository"; Layout.alignment: Qt.AlignHCenter; onClicked: Qt.openUrlExternally("https://github.com/xD-saleem/spud") }
        }
    }

    SpudDialog {
        id: errorDialog
        title: "Unable to open file"
        width: Math.min(window.width - 32, 480)
        standardButtons: Dialog.Ok
        contentItem: Text {
            id: errorMessage
            text: ""
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: foreground
        }
    }
}
