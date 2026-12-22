use std::io::{self, BufRead};

/// A JSONL reader that reuses one buffer per stream and reports malformed
/// UTF-8 or I/O errors as per-line failures instead of aborting the stream.
pub struct JsonlReader<R: BufRead> {
    inner: R,
    buf: Vec<u8>,
    line_no: u64,
    last_error: Option<io::Error>,
}

pub struct LineView<'a> {
    pub line_no: u64,
    pub text: Result<&'a str, &'a io::Error>,
}

impl<R: BufRead> JsonlReader<R> {
    pub fn new(inner: R) -> Self {
        Self {
            inner,
            buf: Vec::with_capacity(4096),
            line_no: 0,
            last_error: None,
        }
    }

    /// Advance to the next line. Returns `None` at end of stream.
    pub fn next_line(&mut self) -> Option<LineView<'_>> {
        self.buf.clear();
        match self.inner.read_until(b'\n', &mut self.buf) {
            Ok(0) => None,
            Ok(_) => {
                self.line_no += 1;
                let mut line = &self.buf[..];
                if line.ends_with(b"\n") {
                    line = &line[..line.len() - 1];
                }
                if line.ends_with(b"\r") {
                    line = &line[..line.len() - 1];
                }
                if self.line_no == 1 && line.starts_with(&[0xEF, 0xBB, 0xBF]) {
                    line = &line[3..];
                }
                let line_no = self.line_no;
                match std::str::from_utf8(line) {
                    Ok(text) => Some(LineView {
                        line_no,
                        text: Ok(text),
                    }),
                    Err(e) => {
                        self.last_error = Some(io::Error::new(io::ErrorKind::InvalidData, e));
                        Some(LineView {
                            line_no,
                            text: Err(self.last_error.as_ref().expect("error stored")),
                        })
                    }
                }
            }
            Err(e) => {
                self.line_no += 1;
                let line_no = self.line_no;
                self.last_error = Some(e);
                Some(LineView {
                    line_no,
                    text: Err(self.last_error.as_ref().expect("error stored")),
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn strips_crlf_and_first_line_bom() {
        let data = b"\xEF\xBB\xBF{\"a\":1}\r\nsecond\n";
        let mut reader = JsonlReader::new(Cursor::new(&data[..]));
        let first = reader.next_line().unwrap();
        assert_eq!(first.line_no, 1);
        assert_eq!(first.text.unwrap(), "{\"a\":1}");
        let second = reader.next_line().unwrap();
        assert_eq!(second.line_no, 2);
        assert_eq!(second.text.unwrap(), "second");
        assert!(reader.next_line().is_none());
    }

    #[test]
    fn reports_invalid_utf8_line_and_continues() {
        let data = b"ok\n\xFF\xFE\nlater\n";
        let mut reader = JsonlReader::new(Cursor::new(&data[..]));
        assert_eq!(reader.next_line().unwrap().text.unwrap(), "ok");
        let bad = reader.next_line().unwrap();
        assert_eq!(bad.line_no, 2);
        assert!(bad.text.is_err());
        let later = reader.next_line().unwrap();
        assert_eq!(later.line_no, 3);
        assert_eq!(later.text.unwrap(), "later");
    }
}
