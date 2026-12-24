// A value that stays from one turn of a loop to the next, while what it was
// made of gets a new one.

fn latest(count: u32) -> u32 {
    let mut latest: Option<u32> = None;
    let mut sum: u32 = 0;
    for at in 0..count {
        let ten: u32 = at * 10;
        if at == 1 {
            latest = Some(ten);
        }
        if let Some(kept) = latest {
            sum += kept;
        }
    }
    sum
}

fn latest_by_reference(count: u32) -> u32 {
    let mut latest: Option<u32> = None;
    let mut sum: u32 = 0;
    for at in 0..count {
        let ten: u32 = at * 10;
        if at == 1 {
            latest = Some(ten);
        }
        if let Some(kept) = &latest {
            sum += *kept;
        }
    }
    sum
}

struct Item {
    value: u32,
    more: [u32; 3],
}

fn best(items: &[Item]) -> (u32, u32) {
    let mut best: Option<&Item> = None;
    for at in 0..items.len() {
        let item: &Item = &items[at];
        if best.is_none_or(|best| item.value > best.value) {
            best = Some(item);
        }
    }
    best.map_or((0, 0), |best| (best.value, best.more[1]))
}

fn through_pointer(count: u32) -> u32 {
    let mut kept: u32;
    let mut pointer: *const u32 = std::ptr::null();
    let mut sum: u32 = 0;
    for at in 0..count {
        let ten: u32 = at * 10;
        if !pointer.is_null() {
            sum += unsafe { *pointer };
        }
        kept = ten;
        pointer = &raw const kept;
    }
    sum
}

enum Last {
    Nothing,
    One(u32, u32),
    Two([u32; 2]),
}

fn last(count: u32) -> u32 {
    let mut last: Last = Last::Nothing;
    let mut sum: u32 = 0;
    for at in 0..count {
        let (a, b): (u32, u32) = (at + 1, at * 2);
        match at % 5 {
            1 => last = Last::One(a, b),
            3 => last = Last::Two([b, a]),
            _ => {}
        }
        sum = sum * 3
            + match last {
                Last::Nothing => 0,
                Last::One(a, b) => a + b,
                Last::Two([a, b]) => a * b,
            };
    }
    sum
}

fn main() {
    assert_eq!(latest(4), 30);
    assert_eq!(latest_by_reference(4), 30);
    let items: Vec<Item> = [3u32, 9, 4].into_iter().map(|value| Item { value, more: [0, value + 1, 0] }).collect();
    assert_eq!(best(&items), (9, 10));
    assert_eq!(through_pointer(4), 30);
    assert_eq!(last(8), 6772);
}
