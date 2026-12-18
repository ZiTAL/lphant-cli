//! bencode encoding/decoding.

use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Int(i64),
    Bytes(Vec<u8>),
    List(Vec<Value>),
    Dict(BTreeMap<String, Value>),
}

impl Value {
    pub fn int(value: i64) -> Self {
        Self::Int(value)
    }

    pub fn bytes(value: impl Into<Vec<u8>>) -> Self {
        Self::Bytes(value.into())
    }

    pub fn text(value: impl Into<String>) -> Self {
        Self::Bytes(value.into().into_bytes())
    }

    pub fn list(values: Vec<Value>) -> Self {
        Self::List(values)
    }

    pub fn dict(values: BTreeMap<String, Value>) -> Self {
        Self::Dict(values)
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Bytes(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        std::str::from_utf8(self.as_bytes()?).ok()
    }

    pub fn as_list(&self) -> Option<&[Value]> {
        match self {
            Self::List(values) => Some(values),
            _ => None,
        }
    }

    pub fn as_dict(&self) -> Option<&BTreeMap<String, Value>> {
        match self {
            Self::Dict(values) => Some(values),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.as_dict()?.get(key)
    }
}

const MAX_DEPTH: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BencodeError {
    pub position: usize,
    pub message: &'static str,
}

impl fmt::Display for BencodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "bencode error at {}: {}", self.position, self.message)
    }
}

impl std::error::Error for BencodeError {}

pub fn decode(input: &[u8]) -> Result<Value, BencodeError> {
    let mut decoder = Decoder {
        input,
        position: 0,
        depth: 0,
    };
    let value = decoder.value()?;
    if decoder.position != input.len() {
        return Err(decoder.error("trailing data"));
    }
    Ok(value)
}

pub fn encode(value: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    encode_into(value, &mut out);
    out
}

fn encode_into(value: &Value, out: &mut Vec<u8>) {
    match value {
        Value::Int(number) => {
            out.push(b'i');
            out.extend_from_slice(number.to_string().as_bytes());
            out.push(b'e');
        }
        Value::Bytes(bytes) => {
            out.extend_from_slice(bytes.len().to_string().as_bytes());
            out.push(b':');
            out.extend_from_slice(bytes);
        }
        Value::List(values) => {
            out.push(b'l');
            for value in values {
                encode_into(value, out);
            }
            out.push(b'e');
        }
        Value::Dict(values) => {
            out.push(b'd');
            for (key, value) in values {
                out.extend_from_slice(key.len().to_string().as_bytes());
                out.push(b':');
                out.extend_from_slice(key.as_bytes());
                encode_into(value, out);
            }
            out.push(b'e');
        }
    }
}

struct Decoder<'a> {
    input: &'a [u8],
    position: usize,
    depth: usize,
}

impl<'a> Decoder<'a> {
    fn error(&self, message: &'static str) -> BencodeError {
        BencodeError {
            position: self.position,
            message,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.input.get(self.position).copied()
    }

    fn value(&mut self) -> Result<Value, BencodeError> {
        if self.depth > MAX_DEPTH {
            return Err(self.error("nesting too deep"));
        }
        match self.peek() {
            Some(b'i') => self.integer(),
            Some(b'l') => self.list(),
            Some(b'd') => self.dict(),
            Some(b'0'..=b'9') => self.bytes(),
            _ => Err(self.error("unexpected token")),
        }
    }

    fn integer(&mut self) -> Result<Value, BencodeError> {
        self.position += 1; // i
        let start = self.position;
        while let Some(byte) = self.peek() {
            if byte == b'e' {
                let text = std::str::from_utf8(&self.input[start..self.position])
                    .map_err(|_| self.error("invalid integer"))?;
                let value = text
                    .parse::<i64>()
                    .map_err(|_| self.error("invalid integer"))?;
                self.position += 1; // e
                return Ok(Value::Int(value));
            }
            if byte == b'-' || byte.is_ascii_digit() {
                self.position += 1;
            } else {
                return Err(self.error("invalid integer"));
            }
        }
        Err(self.error("unterminated integer"))
    }

    fn bytes(&mut self) -> Result<Value, BencodeError> {
        let start = self.position;
        while let Some(byte) = self.peek() {
            if byte == b':' {
                let text = std::str::from_utf8(&self.input[start..self.position])
                    .map_err(|_| self.error("invalid length"))?;
                let length = text
                    .parse::<usize>()
                    .map_err(|_| self.error("invalid length"))?;
                self.position += 1; // :
                let end = self
                    .position
                    .checked_add(length)
                    .ok_or_else(|| self.error("overflow"))?;
                if end > self.input.len() {
                    return Err(self.error("short string"));
                }
                let bytes = self.input[self.position..end].to_vec();
                self.position = end;
                return Ok(Value::Bytes(bytes));
            }
            if byte.is_ascii_digit() {
                self.position += 1;
            } else {
                return Err(self.error("invalid length"));
            }
        }
        Err(self.error("unterminated length"))
    }

    fn list(&mut self) -> Result<Value, BencodeError> {
        self.position += 1; // l
        self.depth += 1;
        let mut values = Vec::new();
        let result = loop {
            match self.peek() {
                Some(b'e') => {
                    self.position += 1;
                    break Ok(Value::List(values));
                }
                Some(_) => match self.value() {
                    Ok(value) => values.push(value),
                    Err(error) => break Err(error),
                },
                None => break Err(self.error("unterminated list")),
            }
        };
        self.depth -= 1;
        result
    }

    fn dict(&mut self) -> Result<Value, BencodeError> {
        self.position += 1; // d
        self.depth += 1;
        let mut values = BTreeMap::new();
        let result = loop {
            match self.peek() {
                Some(b'e') => {
                    self.position += 1;
                    break Ok(Value::Dict(values));
                }
                Some(_) => {
                    let key = match self.bytes() {
                        Ok(key) => key,
                        Err(error) => break Err(error),
                    };
                    let Some(key) = key.as_str().map(str::to_string) else {
                        break Err(self.error("dictionary key is not UTF-8"));
                    };
                    match self.value() {
                        Ok(value) => {
                            values.insert(key, value);
                        }
                        Err(error) => break Err(error),
                    }
                }
                None => break Err(self.error("unterminated dictionary")),
            }
        };
        self.depth -= 1;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_scalars_and_containers() {
        assert_eq!(decode(b"i42e").unwrap(), Value::Int(42));
        assert_eq!(decode(b"4:spam").unwrap(), Value::text("spam"));
        assert_eq!(
            decode(b"l4:spami7ee").unwrap(),
            Value::list(vec![Value::text("spam"), Value::Int(7)])
        );

        let dict = decode(b"d3:bar4:spam3:fooi42ee").unwrap();
        assert_eq!(dict.get("bar").unwrap().as_str(), Some("spam"));
        assert_eq!(dict.get("foo").unwrap().as_int(), Some(42));
    }

    #[test]
    fn round_trip() {
        let dict = decode(b"d3:bar4:spam3:fooi42ee").unwrap();
        assert_eq!(decode(&encode(&dict)).unwrap(), dict);
    }

    #[test]
    fn rejects_malformed() {
        assert!(decode(b"i42").is_err());
        assert!(decode(b"4:spa").is_err());
        assert!(decode(b"l4:spam").is_err());
        assert!(decode(b"i42eX").is_err());
    }

    #[test]
    fn rejects_deeply_nested_bencode() {
        let mut nested = vec![b'l'; 300];
        nested.extend(std::iter::repeat_n(b'e', 300));
        let error = decode(&nested).unwrap_err();
        assert!(error.to_string().contains("nesting too deep"), "{error}");
    }

    #[test]
    fn random_and_truncated_bencode_never_panics() {
        let mut state = 0x1357_9BDFu32;
        for length in 0..96u32 {
            for _ in 0..8 {
                let mut bytes = Vec::with_capacity(length as usize);
                for _ in 0..length {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    bytes.push(state as u8);
                }
                let _ = decode(&bytes);
            }
        }
    }
}
