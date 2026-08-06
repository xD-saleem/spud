import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15
import QtQuick.Dialogs

ApplicationWindow {
    id: window
    visible: true
    width: 1300
    height: 820
    title: "JSON Studio"
    color: "#f5f5f5"

    property string selectedJson: ""
    property string activeJsonPath: "$."
    property string fileSizeString: "Size: ---"
    property string loadTimeString: "Load: ---"

    Component.onCompleted: {
        console.log("Auto loading JSON...")

        const testPath =
            "file:///home/slim/repos/saleem/rust/spud/src/json_viewer_engine/testdata/veryNested.json"

        jsonHandler.loadJson(testPath)
    }

    Connections {
        target: jsonHandler

        function onJsonLoaded(result) {
            selectedJson = result
        }
    }

    Connections {
        target: jsonModel

        function onScrollToRow(row) {
            jsonListView.currentIndex = row
            jsonListView.positionViewAtIndex(row, ListView.Center)
        }

        function onSearchPositionChanged(current, total) {
            searchPosition.text = current + "/" + total
        }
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
            Menu { title: "View" }
            Menu { title: "Help" }
        }

        ToolBar {
            width: parent.width
            height: 34

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 4
                anchors.rightMargin: 4
                spacing: 4

                ToolButton {
                    text: "Aa"
                    implicitWidth: 40
                    implicitHeight: 26
                    checkable: true
                    onClicked: jsonHandler.toggleCaseInsensitive(checked);
                }

                ToolButton {
                    text: ".*"
                    implicitWidth: 40
                    onClicked: jsonHandler.toggleRegex(checked);
                    checkable: true
                    implicitHeight: 26
                }

                TextField {
                    id: searchField

                    Layout.fillWidth: true
                    implicitHeight: 26
                    placeholderText: "Search..."

                    onAccepted: jsonHandler.find(text)
                }

                ToolButton {
                    text: "<"
                    implicitWidth: 36
                    implicitHeight: 26
                    onClicked: jsonHandler.previousSearchResult()
                }

                ToolButton {
                    text: ">"
                    implicitWidth: 36
                    implicitHeight: 26
                    onClicked: jsonHandler.nextSearchResult()
                }

                Text {
                    id: searchPosition

                    Layout.preferredWidth: 50
                    text: "0/0"
                    color: "#333333"
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }
    }

    FileDialog {
        id: fileDialog
        title: "Open JSON"
        nameFilters: ["JSON files (*.json)", "All files (*)"]

        onAccepted: jsonHandler.loadJson(selectedFile)
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: "#ffffff"

            ListView {
                id: jsonListView

                anchors.fill: parent
                model: jsonModel
                clip: true
                currentIndex: -1
                boundsBehavior: Flickable.StopAtBounds

                ScrollBar.vertical: ScrollBar {
                    policy: ScrollBar.AlwaysOn
                }

                delegate: Rectangle {
                    id: rowDelegate

                    required property int index
                    required property string displayLabel
                    required property string highlightedLabel
                    required property int depth
                    required property bool hasChildren
                    required property bool expanded
                    required property bool searchHit

                    width: jsonListView.width
                    height: 24

                    color: searchHit
                           ? "#d6d6d6"
                           : (ListView.isCurrentItem
                              ? "#cce4f7"
                              : (index % 2 === 0
                                 ? "#ffffff"
                                 : "#f7fbff"))

                    RowLayout {
                        anchors.fill: parent
                        spacing: 4

                        Item {
                            Layout.preferredWidth: 10 + depth * 16
                            Layout.fillHeight: true
                        }

                        Item {
                            Layout.preferredWidth: 18
                            Layout.fillHeight: true

                            Text {
                                anchors.centerIn: parent

                                text: hasChildren
                                      ? (expanded ? "⊟" : "⊞")
                                      : ""

                                color: "#555555"
                                font.pixelSize: 14
                                horizontalAlignment: Text.AlignHCenter
                                verticalAlignment: Text.AlignVCenter
                            }

                            MouseArea {
                                anchors.fill: parent
                                enabled: hasChildren

                                onClicked: function(mouse) {
                                    mouse.accepted = true

                                    if (expanded)
                                        jsonHandler.collapseJsonNode(index)
                                    else
                                        jsonHandler.expandJsonNode(index)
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
                          color: "#111111"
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
                            activeJsonPath = "$." + displayLabel
                            selectedJson = displayLabel

                            console.log("Selected:", displayLabel)
                            // Right-click opens the menu
                            if (mouse.button === Qt.RightButton) {
                                rowContextMenu.popup()
                            }
                        }
                    }

                    Menu {
                      id: rowContextMenu

                      MenuItem {
                          text: "Copy Key"
                          onTriggered: {
                              jsonHandler.copyToClipboard(false, index)
                          }
                      }
                      MenuItem {
                          text: "Copy Value"
                          onTriggered: {
                              jsonHandler.copyToClipboard(true, index)
                          }
                      }
                      MenuItem {
                          text: "Copy Path"
                          onTriggered: {
                              console.log("TODO path")
                          }
                      }
                  }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            height: 22
            color: "#f0f0f0"

            Text {
                anchors.left: parent.left
                anchors.leftMargin: 8
                anchors.verticalCenter: parent.verticalCenter

                text: activeJsonPath
                font.pixelSize: 12
            }
        }

        Rectangle {
            Layout.fillWidth: true
            height: 22
            color: "#eaeaea"

            RowLayout {
                anchors.fill: parent

                Text {
                    Layout.preferredWidth: 60
                    text: "JSON"
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }

                Text {
                    Layout.preferredWidth: 180
                    text: fileSizeString
                    verticalAlignment: Text.AlignVCenter
                }

                Item {
                    Layout.fillWidth: true
                }

                Text {
                    Layout.preferredWidth: 140
                    text: loadTimeString
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }
    }
}
