//! The values that statements work with.

use super::{Maker, Type};

impl Maker {
    pub fn simple(&mut self, ty: Type) -> String {
        let number: u32 = self.below(9);
        match ty {
            Type::Number => format!("{}.wrapping_add({number})", self.turn()),
            Type::Bool => format!("{} > {number}", self.turn()),
            Type::Maybe if number.is_multiple_of(2) => "None::<u32>".into(),
            Type::Maybe => format!("Some({})", self.turn()),
            Type::Pair => format!("Pair {{ left: {}, both: ({number}, 2) }}", self.turn()),
            Type::Kind if number.is_multiple_of(2) => "Kind::Nothing".into(),
            Type::Kind => format!("Kind::One({})", self.turn()),
            Type::Three => format!("[{}, {number}, 1]", self.turn()),
            Type::MaybePair => "None::<(u32, Pair)>".into(),
            Type::Many => format!("vec![{}, {number}]", self.turn()),
            Type::Token => format!("token({}, {number})", self.turn()),
            Type::Ring => ["ONE", "TWO", "THREE"][number as usize % 3].into(),
        }
    }

    pub fn value(&mut self, ty: Type, depth: u32) -> String {
        if depth == 0 || self.below(6) == 0 {
            return match self.below(3) {
                0 => self.simple(ty),
                _ if !ty.is_copy() => format!("{}.clone()", self.local(ty)),
                _ => self.local(ty),
            };
        }
        if self.below(5) == 0
            && let Some(call) = self.call(ty, depth - 1)
        {
            return call;
        }
        let number = |maker: &mut Maker| maker.value(Type::Number, depth - 1);
        match ty {
            Type::Ring => format!("*{}.next", self.local(Type::Ring)),
            Type::Number => self.number(depth),
            Type::Bool => match self.below(5) {
                0 => format!("({} < {})", number(self), number(self)),
                1 => format!("!{}", self.value(Type::Bool, depth - 1)),
                2 => format!("({} == {})", self.value(Type::Maybe, depth - 1), self.value(Type::Maybe, depth - 1)),
                3 => format!("({} && {})", self.value(Type::Bool, depth - 1), self.value(Type::Bool, depth - 1)),
                _ => format!("{}.iter().any(|one| *one == {})", self.local(Type::Three), number(self)),
            },
            Type::Maybe => match self.below(6) {
                0 | 1 => format!("Some({})", number(self)),
                2 => format!("{}.map(|one| one ^ {})", self.value(Type::Maybe, depth - 1), number(self)),
                3 => format!("{}.checked_sub({})", number(self), number(self)),
                4 => format!("{}.first().copied()", self.local(Type::Many)),
                _ => format!("{}.map(|(one, pair)| one.wrapping_add(pair.left))", self.value(Type::MaybePair, depth - 1)),
            },
            Type::Pair => match self.below(3) {
                0 => format!("Pair {{ left: {}, ..{} }}", number(self), self.value(Type::Pair, depth - 1)),
                1 => format!("Pair {{ left: {}, both: ({}, {}) }}", number(self), number(self), number(self)),
                _ => format!("(if {} {{ {} }} else {{ {} }})", self.value(Type::Bool, depth - 1), self.value(Type::Pair, depth - 1), self.value(Type::Pair, depth - 1)),
            },
            Type::Kind => match self.below(3) {
                0 => format!("Kind::One({})", number(self)),
                1 => format!("Kind::Two {{ a: {}, pair: {} }}", number(self), self.value(Type::Pair, depth - 1)),
                _ => format!("(if {} {{ {} }} else {{ {} }})", self.value(Type::Bool, depth - 1), self.value(Type::Kind, depth - 1), self.value(Type::Kind, depth - 1)),
            },
            Type::Three => match self.below(3) {
                0 => format!("[{}, {}, {}]", number(self), number(self), number(self)),
                1 => {
                    let three: String = self.local(Type::Three);
                    format!("[{three}[2], {three}[0], {three}[1]]")
                }
                _ => format!("{}.map(|one| one.wrapping_mul({}))", self.value(Type::Three, depth - 1), number(self)),
            },
            Type::MaybePair => match self.below(3) {
                0 => "None::<(u32, Pair)>".into(),
                1 => format!("Some(({}, {}))", number(self), self.value(Type::Pair, depth - 1)),
                _ => format!("{}.zip(Some({}))", self.value(Type::Maybe, depth - 1), self.value(Type::Pair, depth - 1)),
            },
            Type::Token => match self.below(3) {
                0 => format!("Token {{ number: {}, pair: {}, more: [7, 8, 9] }}", number(self), self.value(Type::Pair, depth - 1)),
                1 => format!("{}.turned({})", self.value(Type::Token, depth - 1), number(self)),
                _ => format!("through({})", self.value(Type::Token, depth - 1)),
            },
            Type::Many => match self.below(3) {
                0 => format!("{}.to_vec()", self.value(Type::Three, depth - 1)),
                1 => format!("{}.iter().map(|one| one ^ {}).collect::<Vec<u32>>()", self.local(Type::Many), number(self)),
                _ => format!("{}.into_iter().chain({}).collect::<Vec<u32>>()", self.value(Type::Maybe, depth - 1), self.value(Type::Three, depth - 1)),
            },
        }
    }

    fn number(&mut self, depth: u32) -> String {
        let one: String = self.value(Type::Number, depth - 1);
        match self.below(18) {
            0 => format!("{one}.wrapping_add({})", self.value(Type::Number, depth - 1)),
            1 => format!("{one}.wrapping_mul({})", self.below(100)),
            2 => format!("({one} ^ {})", self.value(Type::Number, depth - 1)),
            3 => format!("({one} >> {})", self.below(32)),
            4 => format!("({one} / {})", 1 + self.below(9)),
            5 => format!("{}.sum()", self.value(Type::Pair, depth - 1)),
            6 => format!("{}.number()", self.local(Type::Kind)),
            7 => format!("{}.unwrap_or({one})", self.value(Type::Maybe, depth - 1)),
            8 => format!("{}[({one} % 3) as usize]", self.local(Type::Three)),
            9 => format!("(*larger(&{one}, &{}))", self.value(Type::Number, depth - 1)),
            10 => format!("{}.iter().fold({one}, |all, one| all.rotate_left(3) ^ one)", self.local(Type::Many)),
            11 => format!("{}.value", self.local(Type::Ring)),
            12 => format!("u32::from({})", self.value(Type::Bool, depth - 1)),
            13 => format!("u32::from({one} as u8)"),
            14 => format!("((({one} as i32) >> {}) as u32)", self.below(20)),
            15 => format!("(match ({one}) {{ n if n < 40 => n * 3 + 1, n => n - 40 }})"),
            16 => format!("{}.both()", self.local(Type::Token)),
            _ => self.turn(),
        }
    }
}
