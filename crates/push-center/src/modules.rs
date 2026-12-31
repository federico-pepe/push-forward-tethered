//! The built-in modules: the program starts itself again for each one.

use push_host::host::BuiltIn;
use push_host::manifest::Manifest;
use std::io;

const MODULE: &str = "module";

/// Call this first in `main`, before a window or a file is open. True: we were a module, now end.
/// `words`: without the name of the program.
pub fn ran(words: &[String]) -> bool {
    if words.first().is_none_or(|w| w != MODULE) {
        return false;
    }
    let module = words.get(1).and_then(|id| push_modules::find(id));
    let done = match module {
        Some(module) => module.run().map_err(|e| e.to_string()),
        None => Err("this is only for the app itself. Try: run monitor".into()),
    };
    if let Err(why) = done {
        eprintln!("{why}");
        std::process::exit(1);
    }
    true
}

pub fn built_in() -> io::Result<Vec<BuiltIn>> {
    let me = std::env::current_exe()?;
    let one = |m: &push_modules::Module| BuiltIn {
        manifest: Manifest::built_in(
            (m.id, m.name),
            m.version,
            m.description,
            m.needs_midi_out,
            m.needs_midi_in,
        ),
        command: vec![me.clone().into(), MODULE.into(), m.id.into()],
    };
    Ok(push_modules::ALL.iter().map(one).collect())
}

/// Ids that no add-on can have.
pub fn reserved() -> Vec<&'static str> {
    push_modules::ALL.iter().map(|m| m.id).collect()
}
