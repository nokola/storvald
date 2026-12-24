//! From Cranelift's result to what the player takes.

use cranelift_codegen::binemit::Reloc;
use cranelift_codegen::ir::{ExternalName, Function as IrFunction, LibCall};
use cranelift_codegen::isa::unwind::UnwindInfo;
use cranelift_codegen::{CompiledCode, Context, MachReloc, RelocTarget};
use rinko_player::message::{self, Function, Link, LinkKind, Unwind};

use super::target::Target;
use crate::refusal::Refusal;
use crate::steps::Span;
use crate::world::LineTable;

type Done<T> = Result<T, Refusal>;

/// Makes the machine code of what is in `context`.
///
/// `lines`: for a function of the project itself, whose lines a panic's trace
/// names.
pub(crate) fn finish(target: &Target, context: &mut Context, name: String, lines: Option<&LineTable>) -> Done<Function> {
    if let Err(why) = context.compile(&*target.isa, &mut Default::default()) {
        return Err(Refusal::anywhere(format!("this: Cranelift says {}", cranelift_codegen::print_errors::pretty_error(why.func, why.inner))));
    }
    let made: &CompiledCode = context.compiled_code().ok_or_else(|| Refusal::anywhere("this: Cranelift gave no code"))?;
    let links: Vec<Link> = made.buffer.relocs().iter().map(|reloc| link(target, &context.func, reloc)).collect::<Done<_>>()?;
    let mut places: Vec<(u32, u32)> = Vec::new();
    if let Some(table) = lines {
        for place in made.buffer.get_srclocs_sorted() {
            let line: u32 = table.line(Span { start: place.loc.as_abs().bits() });
            if places.last().is_none_or(|(_, last)| *last != line) {
                places.push((place.start, line));
            }
        }
    }
    Ok(Function {
        name,
        code: made.code_buffer().to_vec(),
        links,
        unwind: unwind(target, made)?,
        file: lines.map(|table| table.file().to_string()).unwrap_or_default(),
        lines: places,
    })
}

fn link(target: &Target, function: &IrFunction, reloc: &MachReloc) -> Done<Link> {
    let kind: LinkKind = match reloc.kind {
        Reloc::Abs8 => LinkKind::Absolute64,
        Reloc::X86PCRel4 | Reloc::X86CallPCRel4 | Reloc::X86CallPLTRel4 => LinkKind::Relative32,
        Reloc::Arm64Call => LinkKind::ArmCall26,
        Reloc::Aarch64AdrPrelPgHi21 => LinkKind::ArmPage21,
        Reloc::Aarch64AddAbsLo12Nc => LinkKind::ArmLow12,
        other => return Err(Refusal::anywhere(format!("a link of the kind {other:?}"))),
    };
    let to: Option<message::Target> = match &reloc.target {
        RelocTarget::ExternalName(ExternalName::User(name)) => function.params.user_named_funcs().get(*name).and_then(|name| target.names.of_number(name.index)),
        RelocTarget::ExternalName(ExternalName::LibCall(call)) => library_name(*call).map(|name| message::Target::Foreign(name.to_string())),
        // An address inside the function's own code.
        RelocTarget::Label(_) | RelocTarget::ExternalName(_) => None,
    };
    let to: message::Target = to.ok_or_else(|| Refusal::anywhere(format!("a link to {:?}", reloc.target)))?;
    Ok(Link { at: reloc.offset, kind, to, add: reloc.addend })
}

/// What C's library calls the functions that Cranelift calls by itself.
fn library_name(call: LibCall) -> Option<&'static str> {
    Some(match call {
        LibCall::CeilF32 => "ceilf",
        LibCall::CeilF64 => "ceil",
        LibCall::FloorF32 => "floorf",
        LibCall::FloorF64 => "floor",
        LibCall::TruncF32 => "truncf",
        LibCall::TruncF64 => "trunc",
        LibCall::NearestF32 => "rintf",
        LibCall::NearestF64 => "rint",
        LibCall::FmaF32 => "fmaf",
        LibCall::FmaF64 => "fma",
        LibCall::Memcpy => "memcpy",
        LibCall::Memset => "memset",
        LibCall::Memmove => "memmove",
        LibCall::Memcmp => "memcmp",
        _ => return None,
    })
}

fn unwind(target: &Target, made: &CompiledCode) -> Done<Unwind> {
    let found: Option<UnwindInfo> = made.create_unwind_info(&*target.isa).map_err(|why| Refusal::anywhere(format!("this: no way out of it for a panic: {why}")))?;
    Ok(match found {
        None => Unwind::None,
        Some(UnwindInfo::WindowsX64(info)) => {
            let mut bytes: Vec<u8> = vec![0; info.emit_size()];
            info.emit(&mut bytes);
            Unwind::Windows(bytes)
        }
        Some(UnwindInfo::SystemV(info)) => eh_frame(target, info)?,
        Some(_) => return Err(Refusal::anywhere("panics on this kind of computer")),
    })
}

/// The table entry that Linux and Mac read, with an address of 0 for the
/// function: the player puts the real one in.
fn eh_frame(target: &Target, info: cranelift_codegen::isa::unwind::systemv::UnwindInfo) -> Done<Unwind> {
    use gimli::write::{Address, EhFrame, EndianVec, FrameTable};
    /// Stands for the function's address, to find where it was written.
    const MARK: u64 = 0x5249_4e4b_4f21_4654;

    let cie = target.isa.create_systemv_cie().ok_or_else(|| Refusal::anywhere("panics on this kind of computer"))?;
    let mut table = FrameTable::default();
    let cie = table.add_cie(cie);
    table.add_fde(cie, info.to_fde(Address::Constant(MARK)));
    let mut section = EhFrame(EndianVec::new(gimli::LittleEndian));
    table.write_eh_frame(&mut section).map_err(|why| Refusal::anywhere(format!("this: no way out of it for a panic: {why}")))?;
    let mut bytes: Vec<u8> = section.0.slice().to_vec();
    let at: usize = bytes.windows(8).position(|eight| eight == MARK.to_le_bytes()).ok_or_else(|| Refusal::anywhere("this: a table for panics without the function"))?;
    bytes[at..at + 8].fill(0);
    Ok(Unwind::EhFrame { bytes, function_at: at as u32 })
}
