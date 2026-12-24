//! Small functions in x64 machine code, written by hand, for the tests.

use crate::message::{Change, Data, DataKind, Function, Link, LinkKind, Target, Unwind};

/// The registers a function gets its first two arguments in, as the bits of
/// the instructions below: Windows has its own.
const FIRST_ARG: u8 = if cfg!(windows) { 1 } else { 7 };
const SECOND_ARG: u8 = if cfg!(windows) { 2 } else { 6 };

pub fn change(functions: Vec<Function>, data: Vec<Data>) -> Change {
    Change { number: 1, functions, data, ..Change::default() }
}

pub fn function(name: &str) -> Target {
    Target::Function(name.into())
}

pub fn data(name: &str) -> Target {
    Target::Data(name.into())
}

pub fn foreign(name: &str) -> Target {
    Target::Foreign(name.into())
}

/// A function that takes 40 bytes of stack, as one must that calls another.
/// Its lines: 10 at its start, 11 from the last call on.
pub struct Asm {
    code: Vec<u8>,
    links: Vec<Link>,
    call_at: u32,
}

impl Asm {
    pub fn new() -> Asm {
        Asm { code: vec![0x48, 0x83, 0xec, 0x28], links: Vec::new(), call_at: 0 }
    }

    pub fn bytes(mut self, bytes: &[u8]) -> Asm {
        self.code.extend_from_slice(bytes);
        self
    }

    /// 4 bytes with the distance to `to`. `behind`: how many bytes of the
    /// instruction follow.
    fn distance(mut self, to: Target, behind: i64) -> Asm {
        self.links.push(Link { at: self.code.len() as u32, kind: LinkKind::Relative32, to, add: -4 - behind });
        self.bytes(&[0; 4])
    }

    pub fn call(mut self, to: Target) -> Asm {
        self.call_at = self.code.len() as u32;
        self.bytes(&[0xe8]).distance(to, 0)
    }

    /// Calls the function whose address is the first word of `table`.
    pub fn call_first_of(self, table: Target) -> Asm {
        self.bytes(&[0xff, 0x15]).distance(table, 0)
    }

    /// `eax = value`
    pub fn number(self, value: i32) -> Asm {
        self.bytes(&[0xb8]).bytes(&value.to_le_bytes())
    }

    /// `eax += value`
    pub fn plus(self, value: i8) -> Asm {
        self.bytes(&[0x83, 0xc0, value as u8])
    }

    /// `eax = *from`
    pub fn load(self, from: Target) -> Asm {
        self.bytes(&[0x8b, 0x05]).distance(from, 0)
    }

    /// `*to += value`
    pub fn add_to(self, to: Target, value: i8) -> Asm {
        self.bytes(&[0x83, 0x05]).distance(to, 1).bytes(&[value as u8])
    }

    /// The first argument of the next call is the address of a piece of data.
    pub fn first_arg_is_address_of(self, name: &str) -> Asm {
        self.bytes(&[0x48, 0x8d, 0x05 | FIRST_ARG << 3]).distance(data(name), 0)
    }

    /// The first argument is kept on the stack.
    pub fn keep_arg(self) -> Asm {
        self.bytes(&[0x48, 0x89, 0x44 | FIRST_ARG << 3, 0x24, 0x20])
    }

    /// What `eax` holds goes to where the kept argument points.
    pub fn store_at_kept_arg(self) -> Asm {
        self.bytes(&[0x48, 0x8b, 0x4c, 0x24, 0x20, 0x89, 0x01])
    }

    /// `rinko_refused(text, length)`
    pub fn refuse(self, text: &str, length: i32) -> Asm {
        self.first_arg_is_address_of(text).bytes(&[0xb8 | SECOND_ARG]).bytes(&length.to_le_bytes()).call(foreign("rinko_refused"))
    }

    /// Never ends, but for `rinko_stopped`.
    pub fn loop_until_stopped(self) -> Asm {
        // `cmp byte [stop], 0; je` back to the `cmp`, the call, `jmp` there
        self.bytes(&[0x80, 0x3d]).distance(foreign("rinko_stop"), 1).bytes(&[0x00, 0x74, 0xf7]).call(foreign("rinko_stopped")).bytes(&[0xeb, 0xf0])
    }

    /// Counts its turns in `TURNS` until `IS_OVER` is not 0, and like every
    /// loop calls `rinko_stopped` where it is asked to stop.
    pub fn loop_until_over(self) -> Asm {
        let looped: Asm = self.add_to(data("TURNS"), 1);
        // `cmp byte [stop], 0; je` over the call
        let looped: Asm = looped.bytes(&[0x80, 0x3d]).distance(foreign("rinko_stop"), 1).bytes(&[0x00, 0x74, 0x05]).call(foreign("rinko_stopped"));
        // `cmp dword [over], 0; je` back to the start
        looped.bytes(&[0x83, 0x3d]).distance(data("IS_OVER"), 1).bytes(&[0x00, 0x74, 0xe2])
    }

    pub fn end(self, name: &str) -> Function {
        let Asm { code, links, call_at } = self.bytes(&[0x48, 0x83, 0xc4, 0x28, 0xc3]);
        let unwind: Unwind = unwind(code.len());
        Function { name: name.into(), code, links, unwind, file: format!("{name}.rs"), lines: vec![(0, 10), (call_at, 11)] }
    }
}

/// Says that the first instruction, 4 bytes long, took 40 bytes of stack.
#[cfg(windows)]
fn unwind(_code_bytes: usize) -> Unwind {
    Unwind::Windows(vec![0x01, 0x04, 0x01, 0x00, 0x04, 0x42, 0x00, 0x00])
}

#[cfg(unix)]
fn unwind(code_bytes: usize) -> Unwind {
    let common: [u8; 20] = [16, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0x78, 16, 0x0c, 7, 8, 0x90, 1, 0, 0];
    let mut bytes: Vec<u8> = common.to_vec();
    bytes.extend_from_slice(&[28, 0, 0, 0, 24, 0, 0, 0]);
    bytes.extend_from_slice(&[0; 8]);
    // Exactly: Linux keeps these ranges in a tree and loses a function whose
    // range another one's reaches into. A panic then ends the program.
    bytes.extend_from_slice(&(code_bytes as u64).to_ne_bytes());
    bytes.extend_from_slice(&[0x44, 0x0e, 48, 0, 0, 0, 0, 0]);
    Unwind::EhFrame { bytes, function_at: 28 }
}

pub fn text(name: &str, text: &str) -> Data {
    Data { name: name.into(), kind: DataKind::Constant, bytes: text.into(), align: 1, links: Vec::new(), init: None }
}

/// 4 bytes that `init` fills.
pub fn made_by(name: &str, kind: DataKind, init: &str) -> Data {
    Data { name: name.into(), kind, bytes: vec![0; 4], align: 4, links: Vec::new(), init: Some(init.into()) }
}

/// Words with the addresses of these.
pub fn table(name: &str, of: &[Target]) -> Data {
    let links = of.iter().enumerate().map(|(at, to)| Link { at: at as u32 * 8, kind: LinkKind::Absolute64, to: to.clone(), add: 0 }).collect();
    Data { name: name.into(), kind: DataKind::Table, bytes: vec![0; of.len() * 8], align: 8, links, init: None }
}

/// `extern "C" fn(to: *mut i32)` that writes this number.
pub fn writes(name: &str, value: i32) -> Function {
    Asm::new().keep_arg().number(value).store_at_kept_arg().end(name)
}
