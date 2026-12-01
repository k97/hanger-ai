//! A server-sent events frame reader, fed the bytes of a provider's stream as they arrive.
//! `wire::read_body` reads a reply this way too (`res.chunk()`), so no SSE crate is needed.
//!
//! A frame is one event: its `event:` name (if any) and its `data:` lines joined with `\n`. Lines end
//! in `\n`, `\r\n` or a lone `\r`, and a line may be split across chunks anywhere, inside a multi-byte
//! character included: the bytes are collected and a line is decoded only when it is whole. Comment
//! lines (`:`), `id:`, `retry:` and unknown fields are ignored, and an event with no `data:` line is not a
//! frame. At the end of the stream `finish` returns an event whose lines are complete but lack the closing
//! blank line; a half-written last line is dropped, so a cut stream never yields half a frame.
//!
//! The reader takes no more than `MAX_BODY_BYTES` of input in all (`SseError::TooLong`). The cap counts the
//! bytes on the wire, not the merged body a whole reply is capped on: each Gemini frame repeats a roughly
//! 300-byte envelope (`usageMetadata`, `responseId`, `modelVersion`), so a very long answer streamed in
//! tiny frames (about 10,000 of them) reaches the cap where the same answer read whole would not. No
//! recording is near it (5 to 6 frames each); a long keyed run is what would show whether it matters.

use super::wire::MAX_BODY_BYTES;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub event: Option<String>,
    pub data: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SseError {
    /// More than the limit has been fed in all.
    TooLong,
    /// A `data:` or `event:` line is not UTF-8.
    NotUtf8,
}

pub struct SseReader {
    line: Vec<u8>,
    /// The last byte fed was `\r`, so a `\n` that follows is the same terminator.
    after_cr: bool,
    event: Option<String>,
    data: Vec<String>,
    fed: usize,
    limit: usize,
}

impl Default for SseReader {
    fn default() -> Self {
        Self::with_limit(MAX_BODY_BYTES)
    }
}

impl SseReader {
    pub fn with_limit(limit: usize) -> Self {
        SseReader { line: Vec::new(), after_cr: false, event: None, data: Vec::new(), fed: 0, limit }
    }

    /// The frames `bytes` completes, in order.
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Vec<Frame>, SseError> {
        self.fed += bytes.len();
        if self.fed > self.limit {
            return Err(SseError::TooLong);
        }
        let mut out = Vec::new();
        for &b in bytes {
            if std::mem::take(&mut self.after_cr) && b == b'\n' {
                continue;
            }
            match b {
                b'\r' | b'\n' => {
                    self.after_cr = b == b'\r';
                    let line = std::mem::take(&mut self.line);
                    self.take_line(&line, &mut out)?;
                }
                _ => self.line.push(b),
            }
        }
        Ok(out)
    }

    /// The end of the stream: the event whose lines were complete but not closed by a blank line, if any.
    pub fn finish(&mut self) -> Option<Frame> {
        self.dispatch()
    }

    fn take_line(&mut self, line: &[u8], out: &mut Vec<Frame>) -> Result<(), SseError> {
        if line.is_empty() {
            out.extend(self.dispatch());
            return Ok(());
        }
        let (name, value) = match line.iter().position(|b| *b == b':') {
            Some(i) => (&line[..i], line[i + 1..].strip_prefix(b" ").unwrap_or(&line[i + 1..])),
            None => (line, &line[line.len()..]),
        };
        match name {
            b"data" => self.data.push(String::from_utf8(value.to_vec()).map_err(|_| SseError::NotUtf8)?),
            b"event" => self.event = Some(String::from_utf8(value.to_vec()).map_err(|_| SseError::NotUtf8)?),
            _ => {}
        }
        Ok(())
    }

    fn dispatch(&mut self) -> Option<Frame> {
        let event = self.event.take();
        if self.data.is_empty() {
            return None;
        }
        Some(Frame { event, data: std::mem::take(&mut self.data).join("\n") })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(chunks: &[&[u8]]) -> Vec<Frame> {
        let mut r = SseReader::default();
        let mut got = Vec::new();
        for c in chunks {
            got.extend(r.feed(c).unwrap());
        }
        got.extend(r.finish());
        got
    }

    fn data(of: &[Frame]) -> Vec<&str> {
        of.iter().map(|f| f.data.as_str()).collect()
    }

    #[test]
    fn crlf_cr_and_lf_each_end_a_line_and_a_split_crlf_is_one_terminator() {
        assert_eq!(data(&frames(&[b"data: a\r\n\r\ndata: b\n\ndata: c\r\rdata: d\r\n", b"\r\n"])), ["a", "b", "c", "d"]);
        // The \r ends the last chunk and the \n opens the next: still one terminator, not a blank line that would split the event.
        assert_eq!(data(&frames(&[b"data: x\r", b"\ndata: y\r", b"\n\r\n"])), ["x\ny"]);
    }

    #[test]
    fn comments_other_fields_and_an_event_with_no_data_are_not_frames() {
        let got = frames(&[b": ping\r\n\r\nid: 7\nretry: 100\n\nevent: only-a-name\n\nevent: message\ndata: {\"a\":1}\n\n"]);
        assert_eq!(got, [Frame { event: Some("message".into()), data: "{\"a\":1}".into() }]);
        // The name of a dropped event does not leak onto the next frame.
        assert_eq!(frames(&[b"event: gone\n\ndata: kept\n\n"]), [Frame { event: None, data: "kept".into() }]);
    }

    #[test]
    fn data_lines_join_with_a_newline_and_one_leading_space_is_dropped() {
        assert_eq!(data(&frames(&[b"data: one\ndata:two\ndata:  three\ndata\n\n"])), ["one\ntwo\n three\n"]);
    }

    #[test]
    fn a_line_split_anywhere_comes_out_the_same() {
        let whole: &[u8] = b": ping\r\nevent: message\r\ndata: {\"a\":1}\r\n\r\ndata:{\"b\":2}\r\n\r\n";
        let want = frames(&[whole]);
        assert_eq!(want.len(), 2);
        for cut in 0..whole.len() {
            assert_eq!(frames(&[&whole[..cut], &whole[cut..]]), want, "cut at {cut}");
        }
    }

    #[test]
    fn a_multibyte_character_split_across_chunks_stays_whole() {
        let line = "data: {\"t\":\"é世🙂\"}\n\n".as_bytes();
        for cut in 0..line.len() {
            assert_eq!(data(&frames(&[&line[..cut], &line[cut..]])), ["{\"t\":\"é世🙂\"}"], "cut at {cut}");
        }
    }

    #[test]
    fn a_last_event_with_complete_lines_but_no_blank_line_is_kept_and_a_half_line_is_not() {
        assert_eq!(data(&frames(&[b"data: a\n\ndata: b\n"])), ["a", "b"]);
        assert_eq!(data(&frames(&[b"data: a\n\ndata: {\"b\":"])), ["a"]);
        assert_eq!(data(&frames(&[b"data: a\ndata: {\"b\":"])), ["a"]);
    }

    #[test]
    fn a_data_line_that_is_not_utf8_is_an_error_and_a_comment_that_is_not_is_ignored() {
        let mut r = SseReader::default();
        assert_eq!(r.feed(b"data: \xff\xfe\n"), Err(SseError::NotUtf8));
        let mut r = SseReader::default();
        assert_eq!(r.feed(b": \xff\xfe\ndata: ok\n\n").unwrap().len(), 1);
    }

    #[test]
    fn a_stream_over_the_limit_is_too_long_however_it_is_cut_up() {
        let mut r = SseReader::with_limit(16);
        assert!(r.feed(b"data: 123456\n\n").is_ok()); // 14 bytes
        assert_eq!(r.feed(b"data: x\n\n"), Err(SseError::TooLong)); // 23 in all
        // One unterminated line counts too, so a stream with no line breaks cannot grow without bound.
        let mut r = SseReader::with_limit(8);
        assert!(r.feed(b"data: aa").is_ok());
        assert_eq!(r.feed(b"a"), Err(SseError::TooLong));
        // The default limit is the reply-body one.
        assert_eq!(SseReader::default().limit, MAX_BODY_BYTES);
    }
}
