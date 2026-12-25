//! Small functions in x64 machine code, written by hand, for the tests.

use crate::message::{AtPanic, Change, Data, DataKind, DropAtPanic, Function, LineAt, Link, LinkKind, Target, Unwind};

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
    at_panic: AtPanic,
}

impl Asm {
    pub fn new() -> Asm {
        Asm { code: vec![0x48, 0x83, 0xec, 0x28], links: Vec::new(), call_at: 0, at_panic: AtPanic::default() }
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

    /// Keeps a number on the stack, 32 or 36 bytes from its pointer.
    pub fn keep(self, value: i32, at: u8) -> Asm {
        self.bytes(&[0xc7, 0x44, 0x24, at]).bytes(&value.to_le_bytes())
    }

    /// A panic out of the last call has `function` drop what is at `at` on the
    /// stack, before what was named for this call until now.
    pub fn then_drops(mut self, function: &str, at: i32, behind: Option<u32>, flag_at: Option<i32>) -> Asm {
        let returns_to: u32 = self.code.len() as u32;
        let AtPanic { calls, drops } = &mut self.at_panic;
        let then: Option<u32> = calls.pop_if(|(call, _)| *call == returns_to).map(|(_, first)| first);
        calls.push((returns_to, drops.len() as u32));
        drops.push(DropAtPanic { at, behind, extra_at: None, flag_at, function: function.into(), then });
        self
    }

    /// `eax = NAME * 10 + *kept argument; NAME = eax`
    pub fn append_to(self, name: &str) -> Asm {
        let appended: Asm = self.bytes(&[0x69, 0x05]).distance(data(name), 4).bytes(&10_i32.to_le_bytes()).bytes(&[0x48, 0x8b, 0x4c, 0x24, 0x20, 0x03, 0x01]);
        appended.bytes(&[0x89, 0x05]).distance(data(name), 0)
    }

    /// What `eax` holds goes to where the kept argument points.
    pub fn store_at_kept_arg(self) -> Asm {
        self.bytes(&[0x48, 0x8b, 0x4c, 0x24, 0x20, 0x89, 0x01])
    }

    /// The kept argument points to 8 bytes: this function's address goes there.
    pub fn store_address_at_kept_arg(mut self, of: Target) -> Asm {
        self = self.bytes(&[0x48, 0xb8]);
        self.links.push(Link { at: self.code.len() as u32, kind: LinkKind::Absolute64, to: of, add: 0 });
        self.bytes(&[0; 8]).bytes(&[0x48, 0x8b, 0x4c, 0x24, 0x20, 0x48, 0x89, 0x01])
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

    pub fn end(mut self, name: &str) -> Function {
        if !self.at_panic.calls.is_empty() {
            // `nop`: see `AtPanic::calls`
            self = self.bytes(&[0x90]);
        }
        let Asm { code, links, call_at, at_panic } = self.bytes(&[0x48, 0x83, 0xc4, 0x28, 0xc3]);
        let unwind: Unwind = unwind(code.len(), !at_panic.calls.is_empty());
        Function { name: name.into(), code: code.into(), links, libraries: vec![], unwind, at_panic, file: format!("{name}.rs").into(), lines: vec![LineAt { from: 0, within: 0, line: 10 }, LineAt { from: call_at, within: 0, line: 11 }], copied: vec![] }
    }
}

/// Says that the first instruction, 4 bytes long, took 40 bytes of stack.
#[cfg(windows)]
fn unwind(_code_bytes: usize, _has_cleanup: bool) -> Unwind {
    Unwind::Windows(vec![0x01, 0x04, 0x01, 0x00, 0x04, 0x42, 0x00, 0x00])
}

#[cfg(unix)]
fn unwind(code_bytes: usize, has_cleanup: bool) -> Unwind {
    // The common part: at the start the caller's stack is 8 bytes up, with the
    // address to return to between. `zPL`: 8 bytes with a handler's address
    // here, and 8 with a list's in the entry.
    let mut bytes: Vec<u8> = vec![0; 8];
    bytes.extend_from_slice(if has_cleanup { b"\x01zPL\0" } else { b"\x01\0" });
    bytes.extend_from_slice(&[1, 0x78, 16]);
    let handler_at: usize = bytes.len() + 2;
    if has_cleanup {
        bytes.extend_from_slice(&[10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
    bytes.extend_from_slice(&[0x0c, 7, 8, 0x90, 1]);
    let entry: usize = end_part(&mut bytes, 0);
    bytes.extend_from_slice(&[0; 4]);
    bytes.extend_from_slice(&(entry as u32 + 4).to_ne_bytes());
    let function_at: usize = bytes.len();
    bytes.extend_from_slice(&[0; 8]);
    // Exactly: Linux keeps these ranges in a tree and loses a function whose
    // range another one's reaches into. A panic then ends the program.
    bytes.extend_from_slice(&(code_bytes as u64).to_ne_bytes());
    let list_at: usize = bytes.len() + 1;
    if has_cleanup {
        bytes.extend_from_slice(&[8, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
    bytes.extend_from_slice(&[0x44, 0x0e, 48]);
    end_part(&mut bytes, entry);
    Unwind::EhFrame { bytes, function_at: function_at as u32, cleanup_at: has_cleanup.then_some((handler_at as u32, list_at as u32)) }
}

/// Fills a part of the frame up and writes its length at its start. Returns
/// where the next one starts.
#[cfg(unix)]
fn end_part(bytes: &mut Vec<u8>, start: usize) -> usize {
    bytes.resize(bytes.len().next_multiple_of(8), 0);
    let length: u32 = (bytes.len() - start - 4) as u32;
    bytes[start..start + 4].copy_from_slice(&length.to_ne_bytes());
    bytes.len()
}

pub fn text(name: &str, text: &str) -> Data {
    Data { name: name.into(), kind: DataKind::Constant, bytes: text.as_bytes().to_vec().into(), align: 1, links: Vec::new(), init: None }
}

/// 4 bytes that `init` fills.
pub fn made_by(name: &str, kind: DataKind, init: &str) -> Data {
    Data { name: name.into(), kind, bytes: vec![0; 4].into(), align: 4, links: Vec::new(), init: Some(init.into()) }
}

/// Words with the addresses of these.
pub fn table(name: &str, of: &[Target]) -> Data {
    let links = of.iter().enumerate().map(|(at, to)| Link { at: at as u32 * 8, kind: LinkKind::Absolute64, to: *to, add: 0 }).collect();
    Data { name: name.into(), kind: DataKind::Table, bytes: vec![0; of.len() * 8].into(), align: 8, links, init: None }
}

/// `extern "C" fn(to: *mut i32)` that writes this number.
pub fn writes(name: &str, value: i32) -> Function {
    Asm::new().keep_arg().number(value).store_at_kept_arg().end(name)
}
