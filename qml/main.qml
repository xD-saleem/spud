import QtQuick
import QtQuick.Controls
import com.spud.json

ApplicationWindow {
    visible: true
    width: 800
    height: 600

    GuiHandler {
        id: guiHandler
    }

    Button {
        text: "Load JSON"

        onClicked: {
    guiHandler.load_file("/home/slim/repos/saleem/rust/spud/test.json")
}
    }
}
