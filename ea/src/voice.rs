//! Where a command speaks: its answer, and the lines it says beside the answer. From the command
//! line these are standard output and standard error; `ea mcp` gives each call two buffers, so
//! that nothing a command says reaches the standard output that the protocol owns.

use std::io::Write;

pub struct Voice<'a> {
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
}

impl<'a> Voice<'a> {
    pub fn new(out: &'a mut dyn Write, err: &'a mut dyn Write) -> Self {
        Voice { out, err }
    }

    /// The answer. A reader that has gone away, as in `ea check | head`, is not an error of this
    /// tool, so a failed write is let go.
    pub fn say(&mut self, text: &str) {
        let _ = self.out.write_all(text.as_bytes());
    }

    /// A line beside the answer, as `ea: LINE`.
    pub fn warn(&mut self, line: &str) {
        let _ = self.err.write_all(format!("ea: {line}\n").as_bytes());
    }
}

/// A voice on the standard output and error of the process.
pub fn standard<T>(f: impl FnOnce(&mut Voice) -> T) -> T {
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    f(&mut Voice::new(&mut out, &mut err))
}
