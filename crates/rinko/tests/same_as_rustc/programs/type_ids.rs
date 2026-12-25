use std::any::{TypeId, type_name, type_name_of_val};
fn show<T: 'static + ?Sized>() {
    let id: u128 = unsafe { std::mem::transmute(TypeId::of::<T>()) };
    println!("{id:032x} {}", type_name::<T>());
}
fn main() {
    show::<bool>();
    show::<char>();
    show::<i32>();
    show::<u64>();
    show::<f32>();
    show::<str>();
    show::<&'static str>();
    show::<*mut u8>();
    show::<&'static mut [u16]>();
    show::<()>();
    show::<(u8, &'static str)>();
    show::<[u8; 4]>();
    show::<std::marker::PhantomData<u8>>();
    show::<std::fmt::Error>();
    show::<String>();
    show::<Vec<u8>>();
    show::<Option<String>>();
    show::<std::cmp::Ordering>();
    show::<Box<str>>();
    show::<std::io::Error>();
    show::<std::io::ErrorKind>();
    show::<std::num::ParseIntError>();
    show::<std::num::IntErrorKind>();
    show::<std::str::Utf8Error>();
    show::<std::cell::RefCell<u8>>();
    show::<std::cell::UnsafeCell<u8>>();
    show::<std::sync::Mutex<Vec<String>>>();
    show::<std::sync::Arc<u8>>();
    show::<std::pin::Pin<Box<u8>>>();
    show::<std::collections::HashMap<String, u8>>();
    show::<std::mem::ManuallyDrop<u8>>();
    show::<std::path::PathBuf>();
    show::<std::time::Duration>();
    show::<std::num::NonZero<u8>>();
    show::<std::borrow::Cow<'static, str>>();
    show::<std::alloc::Layout>();
    show::<std::net::IpAddr>();
    show::<std::sync::atomic::Ordering>();
    show::<std::env::VarError>();
    show::<std::sync::mpsc::RecvError>();
    show::<std::collections::BTreeMap<u8, Box<[u8]>>>();
    show::<std::process::Child>();
    show::<std::fs::File>();
    show::<std::thread::JoinHandle<()>>();
    show::<std::time::SystemTimeError>();
    show::<std::char::ParseCharError>();
    show::<std::task::Poll<u8>>();
    show::<std::cell::BorrowMutError>();
    show::<std::num::Wrapping<u8>>();
    show::<std::panic::Location<'static>>();
    show::<std::ops::ControlFlow<u8, ()>>();
    // What makes a tuple struct or a variant is a function with a name of its own.
    struct Speed(#[allow(dead_code)] f32);
    for name in [type_name_of_val(&Speed), type_name_of_val(&Speed(0.0)), type_name_of_val(&Some::<u8>), type_name_of_val(&Err::<u8, char>)] {
        println!("{}", name.split_once("::").unwrap().1);
    }
}
