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

        #[qinvokable]
        fn change_message(self: Pin<&mut HelloWorld>);
    }
}

use std::pin::Pin;

#[derive(Default)]
pub struct HelloWorldRust {
    pub message: cxx_qt_lib::QString,
}

impl qobject::HelloWorld {
    pub fn change_message(mut self: Pin<&mut Self>) {
        println!("Hello from Rust!");

        let new_msg = cxx_qt_lib::QString::from("You clicked the button! Blazing fast.");

        self.as_mut().set_message(new_msg);
    }
}
