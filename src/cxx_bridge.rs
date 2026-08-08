#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, message)]
        type HelloWorld = super::HelloWorldRust;

        // FIX: Explicitly name the generated C++ QObject wrapper class here
        #[qinvokable]
        fn change_message(self: Pin<&mut HelloWorld>);
    }
}

use std::pin::Pin;

// Your underlying Rust data state structure
#[derive(Default)]
pub struct HelloWorldRust {
    pub message: cxx_qt_lib::QString,
}

// Implement the logic block targeting the generated wrapper object
impl qobject::HelloWorld {
    pub fn change_message(mut self: Pin<&mut Self>) {
        let new_msg = cxx_qt_lib::QString::from("You clicked the button! Blazing fast.");
        self.as_mut().set_message(new_msg);
    }
}
