// Only what `char` can be compared with says what is in the empty list: there
// must be one such type, as rustc has it.

fn main() {
    let letters: Vec<char> = "ab".chars().skip(2).collect();
    println!("{} {}", letters == vec![], letters.as_slice() == &[]);
}
