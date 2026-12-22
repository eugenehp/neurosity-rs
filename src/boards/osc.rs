//! The part of OSC 1.0 (Open Sound Control) the Neurosity devices send, read
//! messages and (nested) bundles,
//! big-endian arguments, typed strictly — asking for a type the next
//! argument does not have is an error.

/// A typed argument.
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    Int32(i32),
    Float32(f32),
    String(String),
    Blob(Vec<u8>),
    Int64(i64),
    Float64(f64),
    True,
    False,
    Nil,
    Impulse,
    Array(Vec<Arg>),
}

/// An OSC message.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub address: String,
    pub args: Vec<Arg>,
}

/// Why a packet did not parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscError(pub String);

type Parsed<T> = std::result::Result<T, OscError>;

fn err<T>(why: &str) -> Parsed<T> {
    Err(OscError(why.into()))
}

struct Reader<'a> {
    b: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Parsed<&'a [u8]> {
        if self.pos + n > self.b.len() {
            return err("truncated packet");
        }
        let s = &self.b[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    fn u32(&mut self) -> Parsed<u32> {
        Ok(u32::from_be_bytes(
            self.take(4)?.try_into().expect("4 bytes"),
        ))
    }

    fn u64(&mut self) -> Parsed<u64> {
        Ok(u64::from_be_bytes(
            self.take(8)?.try_into().expect("8 bytes"),
        ))
    }

    /// A string: NUL-terminated, padded to four bytes.
    fn string(&mut self) -> Parsed<String> {
        let rest = &self.b[self.pos..];
        let len = rest
            .iter()
            .position(|&c| c == 0)
            .ok_or(OscError("unterminated string".into()))?;
        let s = String::from_utf8_lossy(&rest[..len]).into_owned();
        self.take((len + 4) & !3)?;
        Ok(s)
    }

    fn blob(&mut self) -> Parsed<Vec<u8>> {
        let n = self.u32()? as usize;
        let data = self.take(n)?.to_vec();
        self.take((4 - n % 4) % 4)?;
        Ok(data)
    }
}

fn args(
    r: &mut Reader<'_>,
    tags: &mut std::iter::Peekable<std::str::Chars<'_>>,
    in_array: bool,
) -> Parsed<Vec<Arg>> {
    let mut out = Vec::new();
    while let Some(t) = tags.next() {
        out.push(match t {
            'i' => Arg::Int32(r.u32()? as i32),
            'f' => Arg::Float32(f32::from_bits(r.u32()?)),
            's' | 'S' => Arg::String(r.string()?),
            'b' => Arg::Blob(r.blob()?),
            'h' | 't' => Arg::Int64(r.u64()? as i64),
            'd' => Arg::Float64(f64::from_bits(r.u64()?)),
            'c' | 'r' | 'm' => Arg::Int32(r.u32()? as i32),
            'T' => Arg::True,
            'F' => Arg::False,
            'N' => Arg::Nil,
            'I' => Arg::Impulse,
            '[' => Arg::Array(args(r, tags, true)?),
            ']' if in_array => return Ok(out),
            other => return err(&format!("unknown type tag {other}")),
        });
    }
    if in_array {
        return err("unterminated array");
    }
    Ok(out)
}

fn packet(b: &[u8], out: &mut Vec<Message>) -> Parsed<()> {
    if b.starts_with(b"#bundle\0") {
        let mut r = Reader { b, pos: 8 };
        r.u64()?; // time tag
        while r.pos < b.len() {
            let n = r.u32()? as usize;
            packet(r.take(n)?, out)?;
        }
        return Ok(());
    }
    let mut r = Reader { b, pos: 0 };
    let address = r.string()?;
    let tags = if r.pos < b.len() {
        r.string()?
    } else {
        ",".into()
    };
    let tags = tags
        .strip_prefix(',')
        .ok_or(OscError("missing type tags".into()))?;
    let args = args(&mut r, &mut tags.chars().peekable(), false)?;
    out.push(Message { address, args });
    Ok(())
}

/// The messages of a packet (a message, or a bundle of them, flattened).
pub fn parse(b: &[u8]) -> Parsed<Vec<Message>> {
    let mut out = Vec::new();
    packet(b, &mut out)?;
    Ok(out)
}

/// Writes a message (for tests and simulators).
pub fn encode(address: &str, args: &[Arg]) -> Vec<u8> {
    fn pad_str(out: &mut Vec<u8>, s: &str) {
        out.extend(s.as_bytes());
        out.push(0);
        while !out.len().is_multiple_of(4) {
            out.push(0);
        }
    }
    fn tags(args: &[Arg], t: &mut String) {
        for a in args {
            match a {
                Arg::Int32(_) => t.push('i'),
                Arg::Float32(_) => t.push('f'),
                Arg::String(_) => t.push('s'),
                Arg::Blob(_) => t.push('b'),
                Arg::Int64(_) => t.push('h'),
                Arg::Float64(_) => t.push('d'),
                Arg::True => t.push('T'),
                Arg::False => t.push('F'),
                Arg::Nil => t.push('N'),
                Arg::Impulse => t.push('I'),
                Arg::Array(v) => {
                    t.push('[');
                    tags(v, t);
                    t.push(']');
                }
            }
        }
    }
    fn data(args: &[Arg], out: &mut Vec<u8>) {
        for a in args {
            match a {
                Arg::Int32(v) => out.extend(v.to_be_bytes()),
                Arg::Float32(v) => out.extend(v.to_be_bytes()),
                Arg::String(s) => pad_str(out, s),
                Arg::Blob(b) => {
                    out.extend((b.len() as u32).to_be_bytes());
                    out.extend(b);
                    while !out.len().is_multiple_of(4) {
                        out.push(0);
                    }
                }
                Arg::Int64(v) => out.extend(v.to_be_bytes()),
                Arg::Float64(v) => out.extend(v.to_be_bytes()),
                Arg::Array(v) => data(v, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    pad_str(&mut out, address);
    let mut t = String::from(",");
    tags(args, &mut t);
    pad_str(&mut out, &t);
    data(args, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_and_bundles() {
        let m = encode(
            "/neurosity/notion/abc/raw",
            &[
                Arg::Array(vec![Arg::Float32(1.5); 2]),
                Arg::String("17".into()),
                Arg::Int32(3),
            ],
        );
        let mut bundle = b"#bundle\0".to_vec();
        bundle.extend([0u8; 8]);
        bundle.extend((m.len() as u32).to_be_bytes());
        bundle.extend(&m);
        let msgs = parse(&bundle).unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].address, "/neurosity/notion/abc/raw");
        assert_eq!(msgs[0].args[0], Arg::Array(vec![Arg::Float32(1.5); 2]));
        assert_eq!(msgs[0].args[2], Arg::Int32(3));
        assert!(parse(&m[..m.len() - 2]).is_err());
    }
}
