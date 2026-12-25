//! One question in place of many: whether a number is below another one, and
//! stays below it for a while.

use hir_ty::next_solver::Ty;

use super::super::ranges::Range;
use super::super::types::type_of_place;
use super::sums::Sum;
use crate::code::low_bytes;
use crate::steps::*;
use crate::world::World;

/// Whether `low < high` now, and until one has come `way` closer to the other.
pub struct Question<'db> {
    pub ty: Ty<'db>,
    /// All numbers of `ty`.
    pub any: Range,
    pub low: Side<'db>,
    pub high: Side<'db>,
    pub way: u64,
    pub moves: Moves,
    /// The loop only stops where both are the same: how far `high` is above
    /// `low` says all, even past the end of the type's numbers.
    pub knows_order: bool,
}

pub enum Side<'db> {
    Sum(Sum<'db>),
    /// Of a slice.
    Length(Place<'db>),
}

/// Which side moves. The other one is the same for the whole loop, so what is
/// worked out from it alone is worked out before the loop.
#[derive(Clone, Copy, PartialEq)]
pub enum Moves {
    Low,
    High,
}

/// Writes questions at the end of a block.
pub struct Asker<'a, 'db> {
    world: &'a World<'db>,
    locals: &'a mut Vec<Local<'db>>,
    steps: &'a mut Vec<Step<'db>>,
    span: Span,
}

impl<'a, 'db> Asker<'a, 'db> {
    pub fn new(world: &'a World<'db>, locals: &'a mut Vec<Local<'db>>, steps: &'a mut Vec<Step<'db>>, span: Span) -> Asker<'a, 'db> {
        Asker { world, locals, steps, span }
    }

    /// Whether the answer to all of them is yes.
    pub fn ask(&mut self, questions: &[Question<'db>]) -> Operand<'db> {
        let mut answer: Option<Operand<'db>> = None;
        for question in questions {
            for one in self.answers(question) {
                answer = Some(match answer {
                    None => one,
                    Some(before) => self.answer(BinaryOp::BitAnd, before, one),
                });
            }
        }
        answer.unwrap_or_else(|| self.number(1, self.world.interner().default_types().types.bool))
    }

    /// A new local with the sum. It stays as it is when what the sum is of
    /// changes.
    pub fn keep(&mut self, sum: &Sum<'db>) -> LocalId {
        let usize: Ty<'db> = self.world.interner().default_types().types.usize;
        let value: Operand<'db> = self.sum(sum, usize);
        self.set(usize, Value::Use(value));
        LocalId(self.locals.len() as u32 - 1)
    }

    /// The answer is yes when all of these are.
    fn answers(&mut self, question: &Question<'db>) -> Vec<Operand<'db>> {
        let Question { ty, any, way, .. } = question;
        let (ty, way): (Ty<'db>, i128) = (*ty, i128::from(*way));
        let (low, high): (Operand<'db>, Operand<'db>) = (self.side(&question.low, ty), self.side(&question.high, ty));
        if question.knows_order {
            let mut apart: Operand<'db> = self.set(ty, Value::Binary { op: BinaryOp::SubWraps, left: high, right: low });
            let mut without_sign: Ty<'db> = ty;
            if any.low < 0 {
                without_sign = self.without_sign(*any);
                apart = self.set(without_sign, Value::Cast { how: Cast::Number, from: apart, to: without_sign });
            }
            let way: Operand<'db> = self.number(way, without_sign);
            return vec![self.answer(BinaryOp::Gt, apart, way)];
        }
        // The side that stays the same takes the whole way.
        let mut answers: Vec<Operand<'db>> = Vec::new();
        let (low, high) = match question.moves {
            _ if way == 0 => (low, high),
            Moves::Low if any.low == 0 => (low, self.less(high, way, ty)),
            Moves::Low => {
                let (least, way) = (self.number(any.low + way, ty), self.number(way, ty));
                answers.push(self.answer(BinaryOp::Ge, high.clone(), least));
                (low, self.set(ty, Value::Binary { op: BinaryOp::SubWraps, left: high, right: way }))
            }
            Moves::High => {
                let (most, way) = (self.number(any.high - way, ty), self.number(way, ty));
                answers.push(self.answer(BinaryOp::Le, low.clone(), most));
                (self.set(ty, Value::Binary { op: BinaryOp::AddWraps, left: low, right: way }), high)
            }
        };
        answers.push(self.answer(BinaryOp::Lt, low, high));
        answers
    }

    /// `number - way`, or 0 when it is smaller than that: nothing is below 0
    /// then, and no question is needed for it in the loop.
    fn less(&mut self, number: Operand<'db>, way: i128, ty: Ty<'db>) -> Operand<'db> {
        let way: Operand<'db> = self.number(way, ty);
        let is_enough: Operand<'db> = self.answer(BinaryOp::Ge, number.clone(), way.clone());
        let less: Operand<'db> = self.set(ty, Value::Binary { op: BinaryOp::SubWraps, left: number, right: way });
        let is_enough: Operand<'db> = self.set(ty, Value::Cast { how: Cast::Number, from: is_enough, to: ty });
        let none: Operand<'db> = self.number(0, ty);
        // All bits, or none.
        let mask: Operand<'db> = self.set(ty, Value::Binary { op: BinaryOp::SubWraps, left: none, right: is_enough });
        self.set(ty, Value::Binary { op: BinaryOp::BitAnd, left: less, right: mask })
    }

    fn side(&mut self, side: &Side<'db>, ty: Ty<'db>) -> Operand<'db> {
        match side {
            Side::Length(list) => self.set(ty, Value::Len(list.clone())),
            Side::Sum(sum) => self.sum(sum, ty),
        }
    }

    fn sum(&mut self, sum: &Sum<'db>, ty: Ty<'db>) -> Operand<'db> {
        let mut so_far: Option<Operand<'db>> = None;
        for ((place, _), times) in &sum.times {
            // An address as a `usize`.
            let is_other: bool = type_of_place(self.world, self.locals, place) != Some(ty);
            let mut one: Operand<'db> = Operand::Copy(if is_other { place.then(Part::As(ty)) } else { place.clone() });
            if *times != 1 {
                let times: Operand<'db> = self.number(i128::from(*times), ty);
                one = self.set(ty, Value::Binary { op: BinaryOp::MulWraps, left: one, right: times });
            }
            so_far = Some(match so_far {
                None => one,
                Some(before) => self.set(ty, Value::Binary { op: BinaryOp::AddWraps, left: before, right: one }),
            });
        }
        let number: Operand<'db> = self.number(i128::from(sum.number), ty);
        match so_far {
            Some(before) if sum.number != 0 => self.set(ty, Value::Binary { op: BinaryOp::AddWraps, left: before, right: number }),
            Some(before) => before,
            None => number,
        }
    }

    fn answer(&mut self, op: BinaryOp, left: Operand<'db>, right: Operand<'db>) -> Operand<'db> {
        let bool: Ty<'db> = self.world.interner().default_types().types.bool;
        self.set(bool, Value::Binary { op, left, right })
    }

    fn set(&mut self, ty: Ty<'db>, value: Value<'db>) -> Operand<'db> {
        self.locals.push(Local { ty, name: None });
        let to: Place<'db> = Place::of(LocalId(self.locals.len() as u32 - 1));
        self.steps.push(Step { kind: StepKind::Set { to: to.clone(), value }, span: self.span, at_panic: None });
        Operand::Copy(to)
    }

    fn number(&self, number: i128, ty: Ty<'db>) -> Operand<'db> {
        let size_bytes: u64 = self.world.layout(ty).map_or(8, |layout| layout.size_bytes());
        Operand::Constant(Constant::Bits { bits: low_bytes(number as u128, size_bytes), ty })
    }

    /// The type of the same size as one with the numbers `any`, but without
    /// numbers below 0.
    fn without_sign(&self, any: Range) -> Ty<'db> {
        let types = &self.world.interner().default_types().types;
        match any.high {
            0..=0x7f => types.u8,
            0x80..=0x7fff => types.u16,
            0x8000..=0x7fff_ffff => types.u32,
            _ => types.u64,
        }
    }
}
