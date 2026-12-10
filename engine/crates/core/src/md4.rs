//! MD4 (RFC 1320), the digest used by the eDonkey2000 hash.

#[derive(Clone)]
pub struct Md4 {
    state: [u32; 4],
    buffer: [u8; 64],
    buffered: usize,
    length: u64,
}

impl Default for Md4 {
    fn default() -> Self {
        Self::new()
    }
}

impl Md4 {
    pub fn new() -> Self {
        Self {
            state: [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476],
            buffer: [0; 64],
            buffered: 0,
            length: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.length = self.length.wrapping_add(data.len() as u64);

        if self.buffered > 0 {
            let need = 64 - self.buffered;
            let take = need.min(data.len());
            self.buffer[self.buffered..self.buffered + take].copy_from_slice(&data[..take]);
            self.buffered += take;
            data = &data[take..];
            if self.buffered == 64 {
                let block = self.buffer;
                self.compress(&block);
                self.buffered = 0;
            }
        }

        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            self.compress(&block);
            data = &data[64..];
        }

        if !data.is_empty() {
            self.buffer[..data.len()].copy_from_slice(data);
            self.buffered = data.len();
        }
    }

    pub fn finalize(mut self) -> [u8; 16] {
        let bit_len = self.length.wrapping_mul(8);
        let pad = if self.buffered < 56 {
            56 - self.buffered
        } else {
            120 - self.buffered
        };

        let mut block = [0u8; 128];
        block[0] = 0x80;
        block[pad..pad + 8].copy_from_slice(&bit_len.to_le_bytes());
        self.update(&block[..pad + 8]);

        let mut out = [0u8; 16];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        out
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut x = [0u32; 16];
        for (i, word) in x.iter_mut().enumerate() {
            *word = u32::from_le_bytes(block[i * 4..i * 4 + 4].try_into().unwrap());
        }

        let [mut a, mut b, mut c, mut d] = self.state;

        let f = |x: u32, y: u32, z: u32| (x & y) | (!x & z);
        let g = |x: u32, y: u32, z: u32| (x & y) | (x & z) | (y & z);
        let h = |x: u32, y: u32, z: u32| x ^ y ^ z;

        for i in 0..16 {
            match i % 4 {
                0 => a = a.wrapping_add(f(b, c, d)).wrapping_add(x[i]).rotate_left(3),
                1 => d = d.wrapping_add(f(a, b, c)).wrapping_add(x[i]).rotate_left(7),
                2 => {
                    c = c
                        .wrapping_add(f(d, a, b))
                        .wrapping_add(x[i])
                        .rotate_left(11)
                }
                _ => {
                    b = b
                        .wrapping_add(f(c, d, a))
                        .wrapping_add(x[i])
                        .rotate_left(19)
                }
            }
        }

        const ORDER2: [usize; 16] = [0, 4, 8, 12, 1, 5, 9, 13, 2, 6, 10, 14, 3, 7, 11, 15];
        for (n, &i) in ORDER2.iter().enumerate() {
            match n % 4 {
                0 => {
                    a = a
                        .wrapping_add(g(b, c, d))
                        .wrapping_add(x[i])
                        .wrapping_add(0x5A82_7999)
                        .rotate_left(3)
                }
                1 => {
                    d = d
                        .wrapping_add(g(a, b, c))
                        .wrapping_add(x[i])
                        .wrapping_add(0x5A82_7999)
                        .rotate_left(5)
                }
                2 => {
                    c = c
                        .wrapping_add(g(d, a, b))
                        .wrapping_add(x[i])
                        .wrapping_add(0x5A82_7999)
                        .rotate_left(9)
                }
                _ => {
                    b = b
                        .wrapping_add(g(c, d, a))
                        .wrapping_add(x[i])
                        .wrapping_add(0x5A82_7999)
                        .rotate_left(13)
                }
            }
        }

        const ORDER3: [usize; 16] = [0, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15];
        for (n, &i) in ORDER3.iter().enumerate() {
            match n % 4 {
                0 => {
                    a = a
                        .wrapping_add(h(b, c, d))
                        .wrapping_add(x[i])
                        .wrapping_add(0x6ED9_EBA1)
                        .rotate_left(3)
                }
                1 => {
                    d = d
                        .wrapping_add(h(a, b, c))
                        .wrapping_add(x[i])
                        .wrapping_add(0x6ED9_EBA1)
                        .rotate_left(9)
                }
                2 => {
                    c = c
                        .wrapping_add(h(d, a, b))
                        .wrapping_add(x[i])
                        .wrapping_add(0x6ED9_EBA1)
                        .rotate_left(11)
                }
                _ => {
                    b = b
                        .wrapping_add(h(c, d, a))
                        .wrapping_add(x[i])
                        .wrapping_add(0x6ED9_EBA1)
                        .rotate_left(15)
                }
            }
        }

        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
    }
}

pub fn md4(data: &[u8]) -> [u8; 16] {
    let mut hasher = Md4::new();
    hasher.update(data);
    hasher.finalize()
}

#[cfg(test)]
mod tests {
    use super::{md4, Md4};

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn rfc1320_vectors() {
        assert_eq!(hex(&md4(b"")), "31d6cfe0d16ae931b73c59d7e0c089c0");
        assert_eq!(hex(&md4(b"a")), "bde52cb31de33e46245e05fbdbd6fb24");
        assert_eq!(hex(&md4(b"abc")), "a448017aaf21d8525fc10ae87aa6729d");
        assert_eq!(
            hex(&md4(b"message digest")),
            "d9130a8164549fe818874806e1c7014b"
        );
        assert_eq!(
            hex(&md4(b"abcdefghijklmnopqrstuvwxyz")),
            "d79e1c308aa5bbcdeea8ed63df412da9"
        );
        assert_eq!(
            hex(&md4(
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"
            )),
            "043f8582f241db351ce627e153e7f0e4"
        );
        assert_eq!(
            hex(&md4(
                b"12345678901234567890123456789012345678901234567890123456789012345678901234567890"
            )),
            "e33b4ddc9c38f2199c3e7b164fcc0536"
        );
    }

    #[test]
    fn incremental_matches_one_shot() {
        let data = b"the quick brown fox jumps over the lazy dog";
        let mut hasher = Md4::new();
        for chunk in data.chunks(3) {
            hasher.update(chunk);
        }
        assert_eq!(hasher.finalize(), md4(data));
    }
}
