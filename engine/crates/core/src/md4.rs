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
                compress(&mut self.state, &self.buffer);
                self.buffered = 0;
            }
        }

        while data.len() >= 64 {
            compress(&mut self.state, &data[..64]);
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
}

#[inline(always)]
fn word(block: &[u8], index: usize) -> u32 {
    let offset = index * 4;
    u32::from_le_bytes([
        block[offset],
        block[offset + 1],
        block[offset + 2],
        block[offset + 3],
    ])
}

#[inline(always)]
fn compress(state: &mut [u32; 4], block: &[u8]) {
    let block: &[u8; 64] = block[..64].try_into().expect("MD4 block is 64 bytes");
    let [mut a, mut b, mut c, mut d] = *state;

    macro_rules! step_f {
        ($a:ident, $b:ident, $c:ident, $d:ident, $xi:expr, $s:expr) => {
            $a = $a
                .wrapping_add($d ^ ($b & ($c ^ $d)))
                .wrapping_add($xi)
                .rotate_left($s);
        };
    }
    macro_rules! step_g {
        ($a:ident, $b:ident, $c:ident, $d:ident, $xi:expr, $s:expr) => {
            $a = $a
                .wrapping_add(($b & $c) | ($d & ($b | $c)))
                .wrapping_add($xi)
                .wrapping_add(0x5A82_7999)
                .rotate_left($s);
        };
    }
    macro_rules! step_h {
        ($a:ident, $b:ident, $c:ident, $d:ident, $xi:expr, $s:expr) => {
            $a = $a
                .wrapping_add($b ^ $c ^ $d)
                .wrapping_add($xi)
                .wrapping_add(0x6ED9_EBA1)
                .rotate_left($s);
        };
    }

    // Round 1
    step_f!(a, b, c, d, word(block, 0), 3);
    step_f!(d, a, b, c, word(block, 1), 7);
    step_f!(c, d, a, b, word(block, 2), 11);
    step_f!(b, c, d, a, word(block, 3), 19);
    step_f!(a, b, c, d, word(block, 4), 3);
    step_f!(d, a, b, c, word(block, 5), 7);
    step_f!(c, d, a, b, word(block, 6), 11);
    step_f!(b, c, d, a, word(block, 7), 19);
    step_f!(a, b, c, d, word(block, 8), 3);
    step_f!(d, a, b, c, word(block, 9), 7);
    step_f!(c, d, a, b, word(block, 10), 11);
    step_f!(b, c, d, a, word(block, 11), 19);
    step_f!(a, b, c, d, word(block, 12), 3);
    step_f!(d, a, b, c, word(block, 13), 7);
    step_f!(c, d, a, b, word(block, 14), 11);
    step_f!(b, c, d, a, word(block, 15), 19);

    // Round 2
    step_g!(a, b, c, d, word(block, 0), 3);
    step_g!(d, a, b, c, word(block, 4), 5);
    step_g!(c, d, a, b, word(block, 8), 9);
    step_g!(b, c, d, a, word(block, 12), 13);
    step_g!(a, b, c, d, word(block, 1), 3);
    step_g!(d, a, b, c, word(block, 5), 5);
    step_g!(c, d, a, b, word(block, 9), 9);
    step_g!(b, c, d, a, word(block, 13), 13);
    step_g!(a, b, c, d, word(block, 2), 3);
    step_g!(d, a, b, c, word(block, 6), 5);
    step_g!(c, d, a, b, word(block, 10), 9);
    step_g!(b, c, d, a, word(block, 14), 13);
    step_g!(a, b, c, d, word(block, 3), 3);
    step_g!(d, a, b, c, word(block, 7), 5);
    step_g!(c, d, a, b, word(block, 11), 9);
    step_g!(b, c, d, a, word(block, 15), 13);

    // Round 3
    step_h!(a, b, c, d, word(block, 0), 3);
    step_h!(d, a, b, c, word(block, 8), 9);
    step_h!(c, d, a, b, word(block, 4), 11);
    step_h!(b, c, d, a, word(block, 12), 15);
    step_h!(a, b, c, d, word(block, 2), 3);
    step_h!(d, a, b, c, word(block, 10), 9);
    step_h!(c, d, a, b, word(block, 6), 11);
    step_h!(b, c, d, a, word(block, 14), 15);
    step_h!(a, b, c, d, word(block, 1), 3);
    step_h!(d, a, b, c, word(block, 9), 9);
    step_h!(c, d, a, b, word(block, 5), 11);
    step_h!(b, c, d, a, word(block, 13), 15);
    step_h!(a, b, c, d, word(block, 3), 3);
    step_h!(d, a, b, c, word(block, 11), 9);
    step_h!(c, d, a, b, word(block, 7), 11);
    step_h!(b, c, d, a, word(block, 15), 15);

    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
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

    /// Straightforward loop-based compressor used as a correctness and
    /// performance reference for the unrolled implementation.
    fn reference_compress(state: &mut [u32; 4], block: &[u8]) {
        let mut x = [0u32; 16];
        for (i, word) in x.iter_mut().enumerate() {
            *word = u32::from_le_bytes(block[i * 4..i * 4 + 4].try_into().unwrap());
        }
        let [mut a, mut b, mut c, mut d] = *state;
        let f = |x: u32, y: u32, z: u32| (x & y) | (!x & z);
        let g = |x: u32, y: u32, z: u32| (x & y) | (x & z) | (y & z);
        let h = |x: u32, y: u32, z: u32| x ^ y ^ z;

        for (i, &xi) in x.iter().enumerate() {
            match i % 4 {
                0 => a = a.wrapping_add(f(b, c, d)).wrapping_add(xi).rotate_left(3),
                1 => d = d.wrapping_add(f(a, b, c)).wrapping_add(xi).rotate_left(7),
                2 => c = c.wrapping_add(f(d, a, b)).wrapping_add(xi).rotate_left(11),
                _ => b = b.wrapping_add(f(c, d, a)).wrapping_add(xi).rotate_left(19),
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
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
    }

    fn reference_md4(data: &[u8]) -> [u8; 16] {
        let mut state = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
        let bit_len = (data.len() as u64).wrapping_mul(8);
        let mut message = data.to_vec();
        message.push(0x80);
        while message.len() % 64 != 56 {
            message.push(0);
        }
        message.extend_from_slice(&bit_len.to_le_bytes());
        for block in message.as_chunks::<64>().0 {
            reference_compress(&mut state, block);
        }
        let mut out = [0u8; 16];
        for (i, word) in state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        out
    }

    fn sample_data(len: usize) -> Vec<u8> {
        (0..len)
            .map(|i| ((i.wrapping_mul(31) ^ (i >> 7)) & 0xff) as u8)
            .collect()
    }

    #[test]
    fn optimized_matches_reference_across_lengths() {
        for len in 0..=200 {
            let data = sample_data(len);
            assert_eq!(md4(&data), reference_md4(&data), "len={len}");
        }
        for len in [255, 256, 511, 512, 1000, 4096, 100_000] {
            let data = sample_data(len);
            assert_eq!(md4(&data), reference_md4(&data), "len={len}");
        }
    }

    #[test]
    fn incremental_boundaries_match_reference() {
        let data = sample_data(192);
        for split in 0..=data.len() {
            let mut hasher = Md4::new();
            hasher.update(&data[..split]);
            hasher.update(&data[split..]);
            assert_eq!(hasher.finalize(), reference_md4(&data), "split={split}");
        }
    }

    #[test]
    fn optimized_compressor_outperforms_reference() {
        use std::hint::black_box;
        use std::time::{Duration, Instant};

        let data = sample_data(512 * 1024);
        assert_eq!(md4(&data), reference_md4(&data));

        let mut best_optimized = Duration::MAX;
        let mut best_reference = Duration::MAX;
        for _ in 0..5 {
            let start = Instant::now();
            let digest = black_box(md4(black_box(&data)));
            best_optimized = best_optimized.min(start.elapsed());
            black_box(digest);

            let start = Instant::now();
            let digest = black_box(reference_md4(black_box(&data)));
            best_reference = best_reference.min(start.elapsed());
            black_box(digest);
        }
        eprintln!(
            "md4 optimized {:?} vs reference {:?}",
            best_optimized, best_reference
        );
        assert!(
            best_optimized < best_reference,
            "optimized MD4 should be faster: {:?} vs {:?}",
            best_optimized,
            best_reference
        );
    }
}
