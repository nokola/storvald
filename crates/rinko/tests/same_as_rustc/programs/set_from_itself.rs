// A value that is set from what it leads to: all of it is read before any of
// it is written.

#[derive(Clone, Copy)]
struct Node<'a> {
    next: Option<&'a Node<'a>>,
    after: &'a [Node<'a>],
    value: u32,
}

#[derive(Clone, Copy)]
struct Ring {
    next: &'static Ring,
    value: u32,
}

static ONE: Ring = Ring { next: &TWO, value: 1 };
static TWO: Ring = Ring { next: &THREE, value: 2 };
static THREE: Ring = Ring { next: &ONE, value: 3 };

fn around(count: usize) -> Vec<u32> {
    let mut at: Ring = ONE;
    let mut seen: Vec<u32> = Vec::new();
    for _ in 0..count {
        seen.push(at.value);
        at = *at.next;
    }
    seen
}

fn along(first: Node<'_>) -> Vec<u32> {
    let mut at: Node<'_> = first;
    let mut seen: Vec<u32> = vec![at.value];
    while !at.after.is_empty() {
        at = at.after[0];
        seen.push(at.value);
        if at.next.is_some() {
            at = *at.next.unwrap();
            seen.push(at.value);
        }
    }
    seen
}

fn turned(count: u32) -> (u32, u32, u32) {
    let mut three: (u32, u32, u32) = (1, 2, 3);
    for _ in 0..count {
        three = (three.1, three.2, three.0);
    }
    three
}

fn turned_array(count: u32) -> [u32; 3] {
    let mut three: [u32; 3] = [1, 2, 3];
    for _ in 0..count {
        three = [three[2], three[0], three[1]];
    }
    three
}

fn main() {
    assert_eq!(around(7), [1, 2, 3, 1, 2, 3, 1]);
    let last = [Node { next: None, after: &[], value: 5 }];
    let side = Node { next: None, after: &last, value: 4 };
    let second = [Node { next: Some(&side), after: &[], value: 3 }];
    assert_eq!(along(Node { next: None, after: &second, value: 2 }), [2, 3, 4, 5]);
    assert_eq!(turned(4), (2, 3, 1));
    assert_eq!(turned_array(4), [3, 1, 2]);
}
