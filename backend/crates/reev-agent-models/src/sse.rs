//! Incremental SSE parser. Works on raw byte chunks: multi-byte UTF-8 (Arabic) split across chunks and
//! CRLF/LF/CR line endings are handled; only complete lines are decoded.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SseEvent {
    pub event: Option<String>,
    pub data: String,
    pub id: Option<String>,
}

#[derive(Default)]
pub struct SseParser {
    buf: Vec<u8>,
    event: Option<String>,
    data: Vec<String>,
    id: Option<String>,
    skip_lf: bool,
}
impl SseParser {
    pub fn new() -> Self { Self::default() }
    pub fn feed(&mut self, chunk: &[u8]) -> Vec<SseEvent> {
        let mut out = vec![];
        for &b in chunk {
            if self.skip_lf {
                self.skip_lf = false;
                if b == b'\n' { continue; }
            }
            match b {
                b'\r' => { self.skip_lf = true; self.line(&mut out); }
                b'\n' => self.line(&mut out),
                _ => self.buf.push(b),
            }
        }
        out
    }
    /// Flush a final unterminated event at end of stream.
    pub fn finish(&mut self) -> Vec<SseEvent> {
        let mut out = vec![];
        if !self.buf.is_empty() { self.line(&mut out); }
        self.dispatch(&mut out);
        out
    }
    fn line(&mut self, out: &mut Vec<SseEvent>) {
        let raw = std::mem::take(&mut self.buf);
        let line = String::from_utf8_lossy(&raw).into_owned();
        if line.is_empty() { self.dispatch(out); return; }
        if line.starts_with(':') { return; }
        let (f, v) = match line.split_once(':') {
            Some((f, v)) => (f, v.strip_prefix(' ').unwrap_or(v)),
            None => (line.as_str(), ""),
        };
        match f {
            "event" => self.event = Some(v.to_string()),
            "data" => self.data.push(v.to_string()),
            "id" => self.id = Some(v.to_string()),
            _ => {}
        }
    }
    fn dispatch(&mut self, out: &mut Vec<SseEvent>) {
        if self.data.is_empty() && self.event.is_none() { self.id = None; return; }
        out.push(SseEvent { event: self.event.take(), data: self.data.join("\n"), id: self.id.take() });
        self.data.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn basic_and_split_utf8() {
        let mut p = SseParser::new();
        let s = "event: a\ndata: مرحبا\n\ndata: x\ndata: y\n\n".as_bytes().to_vec();
        let mut ev = vec![];
        for c in s.chunks(3) { ev.extend(p.feed(c)); }
        assert_eq!(ev.len(), 2);
        assert_eq!(ev[0], SseEvent { event: Some("a".into()), data: "مرحبا".into(), id: None });
        assert_eq!(ev[1].data, "x\ny");
    }
    #[test]
    fn crlf_comments_and_flush() {
        let mut p = SseParser::new();
        let ev = p.feed(b": ping\r\ndata: 1\r\n\r\ndata: 2");
        assert_eq!(ev.len(), 1);
        assert_eq!(p.finish()[0].data, "2");
    }
}
