import QtQuick
import QtQuick.Window
import QtQuick.Controls

Window {
    width: 800
    height: 600
    visible: true
    title: "Spud"

    HelloWorld {
        id: backend
    }

    Button {
        text: "Click me"
        anchors.centerIn: parent

        onClicked: backend.change_message()
    }
}
