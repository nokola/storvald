//! Functions behind a pointer, with a type that has a lifetime of theirs.

use std::collections::HashMap;
use std::sync::RwLock;

trait Decoder {
    fn size(&self) -> usize;
}

struct Plain<'a>(&'a [u8]);

impl Decoder for Plain<'_> {
    fn size(&self) -> usize {
        self.0.len()
    }
}

type Hook = Box<dyn for<'a> Fn(&'a [u8]) -> Result<Box<dyn Decoder + 'a>, String> + Send + Sync>;

static HOOKS: RwLock<Option<HashMap<String, Hook>>> = RwLock::new(None);

fn size(name: &str, data: &[u8]) -> Result<usize, String> {
    let hooks = HOOKS.read().unwrap();
    let hook: Option<&Hook> = hooks.as_ref().and_then(|hooks| hooks.get(name));
    let decoder: Box<dyn Decoder + '_> = hook.ok_or("no hook")?(data)?;
    Ok(decoder.size())
}

fn main() {
    println!("{:?}", size("plain", b"abc"));
    HOOKS.write().unwrap().get_or_insert_default().insert("plain".into(), Box::new(|data| Ok(Box::new(Plain(data)))));
    println!("{:?} {:?}", size("plain", b"abc"), size("other", b"abc"));
}
