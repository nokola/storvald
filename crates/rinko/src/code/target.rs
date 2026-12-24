//! The computer the code is for, and how much time to spend on it.

use std::sync::{Arc, Mutex, PoisonError};

use cranelift_codegen::ir::{Type, UserExternalName};
use cranelift_codegen::isa::{self, CallConv, TargetFrontendConfig, TargetIsa};
use cranelift_codegen::settings::{self, Configurable};
use rinko_player::message;
use rustc_hash::FxHashMap;
use target_lexicon::{Architecture, OperatingSystem, Triple};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speed {
    /// Ready soonest: right after a save.
    Quick,
    /// Runs fastest: made behind, when nothing waits for it.
    Best,
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub speed: Speed,
    /// Checks what goes into Cranelift. For tests: it takes as long as the
    /// rest together.
    pub is_checked: bool,
    /// Whether a loop of a live function can be stopped from outside
    /// (`rinko_stop`).
    pub has_stop_checks: bool,
}

/// Which rules a C function is called by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CRules {
    WindowsX64,
    SystemVX64,
    Arm64,
    AppleArm64,
}

pub struct Target {
    pub(crate) isa: Arc<dyn TargetIsa>,
    pub(crate) config: TargetFrontendConfig,
    pub(crate) pointer: Type,
    pub(crate) rules: CRules,
    pub(crate) options: Options,
    pub(crate) names: Names,
}

impl Target {
    /// This computer.
    pub fn host(options: Options) -> Result<Target, String> {
        let builder = cranelift_native::builder().map_err(str::to_string)?;
        Target::new(builder, options)
    }

    /// Another one, such as a phone.
    pub fn of(triple: Triple, options: Options) -> Result<Target, String> {
        let builder = isa::lookup(triple).map_err(|why| why.to_string())?;
        Target::new(builder, options)
    }

    fn new(builder: isa::Builder, options: Options) -> Result<Target, String> {
        let mut flags = settings::builder();
        let is_best: bool = options.speed == Speed::Best;
        let wanted: [(&str, &str); 8] = [
            ("opt_level", if is_best { "speed" } else { "none" }),
            ("regalloc_algorithm", if is_best { "backtracking" } else { "single_pass" }),
            ("enable_verifier", if options.is_checked { "true" } else { "false" }),
            // rustc's own convention gives and takes `i128` in registers.
            ("enable_llvm_abi_extensions", "true"),
            // A frame larger than a page touches each page, so that a stack
            // that is full is noticed and not run over.
            ("enable_probestack", "true"),
            ("probestack_strategy", "inline"),
            ("unwind_info", "true"),
            ("is_pic", "false"),
        ];
        for (name, value) in wanted {
            flags.set(name, value).map_err(|why| format!("{name}: {why}"))?;
        }
        let isa: Arc<dyn TargetIsa> = builder.finish(settings::Flags::new(flags)).map_err(|why| why.to_string())?;
        let triple: &Triple = isa.triple();
        let is_windows: bool = triple.operating_system == OperatingSystem::Windows;
        let rules: CRules = match triple.architecture {
            Architecture::X86_64 if is_windows => CRules::WindowsX64,
            Architecture::X86_64 => CRules::SystemVX64,
            Architecture::Aarch64(_) if triple.operating_system.is_like_darwin() => CRules::AppleArm64,
            Architecture::Aarch64(_) => CRules::Arm64,
            other => return Err(format!("no code for a processor of the kind {other}")),
        };
        Ok(Target { config: isa.frontend_config(), pointer: isa.pointer_type(), rules, options, names: Names::default(), isa })
    }

    pub(crate) fn call_conv(&self) -> CallConv {
        self.isa.default_call_conv()
    }

    pub(crate) fn is_x64(&self) -> bool {
        matches!(self.rules, CRules::WindowsX64 | CRules::SystemVX64)
    }
}

/// A number for each name that code refers to.
///
/// Cranelift knows a function or a piece of data by a number. The same number
/// has to mean the same thing in every function, so that one can be copied
/// into another (`inline`).
#[derive(Default)]
pub(crate) struct Names {
    known: Mutex<Known>,
}

#[derive(Default)]
struct Known {
    numbers: FxHashMap<message::Target, u32>,
    all: Vec<message::Target>,
}

impl Names {
    pub fn number(&self, of: message::Target) -> UserExternalName {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(number) = known.numbers.get(&of) {
            return UserExternalName::new(0, *number);
        }
        let number: u32 = known.all.len() as u32;
        known.all.push(of.clone());
        known.numbers.insert(of, number);
        UserExternalName::new(0, number)
    }

    pub fn of_number(&self, number: u32) -> Option<message::Target> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner).all.get(number as usize).cloned()
    }
}
