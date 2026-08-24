//! Simple line protocol over UART (115200, no parity):
//!
//!   S,<mV>\r\n            filtered ECG sample (256 Hz)
//!   B,<bpm>,<interval> ms e.g. B,72,833
//!   L,<0|1>\r\n            lead state, 1 = lead-off (only on change)
//!
//! Lines starting with `#` are comments (header).

use crate::ecg::Beat;

pub enum Msg<'a> {
    Sample(f32),
    Beat(&'a Beat),
    Lead(bool),
    /// raw text (header/comments), must not contain \n
    Text(&'a str),
}

/// `core::fmt::Write` target for a stack: `buf` always points at the
/// remaining (unwritten) capacity, so bytes get appended front-to-back.
struct MemWriter<'a> {
    buf: &'a mut [u8],
}

impl core::fmt::Write for MemWriter<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let b = s.as_bytes();
        if b.is_empty() {
            return Ok(());
        }
        let n = b.len().min(self.buf.len());
        self.buf[..n].copy_from_slice(&b[..n]);
        self.buf = &mut self.buf[n..];
        if n != b.len() {
            return Err(core::fmt::Error);
        }
        Ok(())
    }
}

/// Format `msg` into `buf`, return the number of bytes written (0 on overflow).
pub fn fmt(msg: &Msg, buf: &mut [u8]) -> usize {
    let mut w = MemWriter { buf };
    let ok = match msg {
        Msg::Sample(v) => write!(w, "S,{:.2}\r\n", v),
        Msg::Beat(b) => write!(w, "B,{},{}\r\n", b.bpm, b.interval_ms),
        Msg::Lead(off) => write!(w, "L,{}\r\n", if *off { 1 } else { 0 }),
        Msg::Text(s) => write!(w, "{}\r\n", s),
    };
    if ok.is_err() {
        return 0;
    }
    buf.len() - w.buf.len()
}
