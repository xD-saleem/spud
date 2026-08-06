use cxx_qt_lib::QString;

#[derive(Default)]
pub struct MyObjectRust;

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");

        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        type MyObject = super::MyObjectRust;

        #[qinvokable]
        fn message(self: &MyObject) -> QString;
    }
}

impl ffi::MyObject {
    fn message(&self) -> QString {
        "Hello from Rust".into()
    }
}
