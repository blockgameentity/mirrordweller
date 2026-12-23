//! A small QR encoder for the device sign-in links (byte mode, level M,
//! versions 1 to 12, up to 287 bytes) The
//! workspace has no QR library this crate can depend on.

/// Modules on one side and which of them are dark.
pub(crate) struct Code {
    pub size: usize,
    dark: Vec<bool>,
}

impl Code {
    pub fn dark(&self, x: usize, y: usize) -> bool {
        self.dark[y * self.size + x]
    }
}

/// `(error correction codewords per block, blocks, total codewords)` at level M.
const LEVEL_M: [(usize, usize, usize); 12] = [
    (10, 1, 26),
    (16, 1, 44),
    (26, 1, 70),
    (18, 2, 100),
    (24, 2, 134),
    (16, 4, 172),
    (18, 4, 196),
    (22, 4, 242),
    (22, 5, 292),
    (26, 5, 346),
    (30, 5, 404),
    (22, 8, 466),
];

/// Encodes `data`, or `None` when it does not fit.
pub(crate) fn encode(data: &[u8]) -> Option<Code> {
    let (version, spec) = LEVEL_M.iter().enumerate().find_map(|(index, spec)| {
        let version = index + 1;
        let capacity = spec.2 - spec.0 * spec.1;
        let header = if version < 10 { 12 } else { 20 };
        (header + data.len() * 8 <= capacity * 8).then_some((version, *spec))
    })?;
    let codewords = interleave(&payload(data, version, spec), spec);
    let mut best: Option<(u32, Grid)> = None;
    for mask in 0..8 {
        let mut grid = Grid::new(version);
        grid.place(&codewords, mask);
        grid.format(mask);
        let penalty = grid.penalty();
        if best.as_ref().is_none_or(|(lowest, _)| penalty < *lowest) {
            best = Some((penalty, grid));
        }
    }
    best.map(|(_, grid)| Code {
        size: grid.size,
        dark: grid.dark,
    })
}

fn payload(data: &[u8], version: usize, (ecc, blocks, total): (usize, usize, usize)) -> Vec<u8> {
    let capacity = total - ecc * blocks;
    let mut bits = Vec::with_capacity(capacity * 8);
    let mut push = |value: usize, len: usize| {
        bits.extend((0..len).rev().map(|bit| (value >> bit) & 1 == 1));
    };
    push(0b0100, 4);
    push(data.len(), if version < 10 { 8 } else { 16 });
    for byte in data {
        push(usize::from(*byte), 8);
    }
    let room = capacity * 8 - bits.len();
    bits.extend(std::iter::repeat_n(false, room.min(4)));
    while bits.len() % 8 != 0 {
        bits.push(false);
    }
    let mut bytes: Vec<u8> = bits
        .chunks(8)
        .map(|chunk| {
            chunk
                .iter()
                .fold(0, |byte, bit| (byte << 1) | u8::from(*bit))
        })
        .collect();
    for pad in [0xec, 0x11].into_iter().cycle() {
        if bytes.len() >= capacity {
            break;
        }
        bytes.push(pad);
    }
    bytes
}

/// Multiplication in GF(256) modulo `x^8 + x^4 + x^3 + x^2 + 1`.
fn multiply(x: u8, y: u8) -> u8 {
    (0..8).rev().fold(0u8, |z, bit| {
        let z = (z << 1) ^ ((z >> 7) * 0x1d);
        z ^ (((y >> bit) & 1) * x)
    })
}

/// The Reed-Solomon remainder of `data` with `degree` check codewords.
fn remainder(data: &[u8], degree: usize) -> Vec<u8> {
    let mut divisor = vec![0u8; degree];
    divisor[degree - 1] = 1;
    let mut root = 1u8;
    for _ in 0..degree {
        for index in 0..degree {
            divisor[index] = multiply(divisor[index], root);
            if index + 1 < degree {
                divisor[index] ^= divisor[index + 1];
            }
        }
        root = multiply(root, 2);
    }
    let mut result = vec![0u8; degree];
    for byte in data {
        let factor = byte ^ result.remove(0);
        result.push(0);
        for (slot, coefficient) in result.iter_mut().zip(&divisor) {
            *slot ^= multiply(*coefficient, factor);
        }
    }
    result
}

fn interleave(data: &[u8], (ecc, blocks, total): (usize, usize, usize)) -> Vec<u8> {
    // The last `total % blocks` blocks carry one data codeword more.
    let short_blocks = blocks - total % blocks;
    let short = total / blocks - ecc;
    let mut rest = data;
    let split: Vec<(&[u8], Vec<u8>)> = (0..blocks)
        .map(|index| {
            let (block, tail) = rest.split_at(short + usize::from(index >= short_blocks));
            rest = tail;
            (block, remainder(block, ecc))
        })
        .collect();
    let mut out = Vec::with_capacity(total);
    for index in 0..=short {
        out.extend(split.iter().filter_map(|(block, _)| block.get(index)));
    }
    for index in 0..ecc {
        out.extend(split.iter().map(|(_, check)| check[index]));
    }
    out
}

struct Grid {
    size: usize,
    dark: Vec<bool>,
    /// Modules that hold a pattern, not data.
    fixed: Vec<bool>,
}

impl Grid {
    fn new(version: usize) -> Self {
        let size = 17 + 4 * version;
        let mut grid = Self {
            size,
            dark: vec![false; size * size],
            fixed: vec![false; size * size],
        };
        for i in 0..size {
            grid.set(6, i, i % 2 == 0);
            grid.set(i, 6, i % 2 == 0);
        }
        for (cx, cy) in [(3, 3), (size - 4, 3), (3, size - 4)] {
            for dy in -4i32..=4 {
                for dx in -4i32..=4 {
                    let (x, y) = (cx as i32 + dx, cy as i32 + dy);
                    if x >= 0 && y >= 0 && x < size as i32 && y < size as i32 {
                        let ring = dx.abs().max(dy.abs());
                        grid.set(x as usize, y as usize, ring != 2 && ring != 4);
                    }
                }
            }
        }
        let centres = alignment(version);
        for (i, &cx) in centres.iter().enumerate() {
            for (j, &cy) in centres.iter().enumerate() {
                let last = centres.len() - 1;
                if (i == 0 && j == 0) || (i == 0 && j == last) || (i == last && j == 0) {
                    continue;
                }
                for dy in 0..5 {
                    for dx in 0..5 {
                        let ring = (dx as i32 - 2).abs().max((dy as i32 - 2).abs());
                        grid.set(cx + dx - 2, cy + dy - 2, ring != 1);
                    }
                }
            }
        }
        // Reserves the format modules; `format` writes them for real.
        grid.format(0);
        if version >= 7 {
            let mut rem = version as u32;
            for _ in 0..12 {
                rem = (rem << 1) ^ ((rem >> 11) * 0x1f25);
            }
            let bits = (version as u32) << 12 | rem;
            for i in 0..18 {
                let on = (bits >> i) & 1 == 1;
                grid.set(size - 11 + i % 3, i / 3, on);
                grid.set(i / 3, size - 11 + i % 3, on);
            }
        }
        grid
    }

    fn set(&mut self, x: usize, y: usize, dark: bool) {
        self.dark[y * self.size + x] = dark;
        self.fixed[y * self.size + x] = true;
    }

    fn format(&mut self, mask: u32) {
        // Level M is `00`, so the data is the mask alone.
        let mut rem = mask;
        for _ in 0..10 {
            rem = (rem << 1) ^ ((rem >> 9) * 0x537);
        }
        let bits = (mask << 10 | rem) ^ 0x5412;
        let bit = |i: usize| (bits >> i) & 1 == 1;
        let size = self.size;
        for i in 0..6 {
            self.set(8, i, bit(i));
        }
        self.set(8, 7, bit(6));
        self.set(8, 8, bit(7));
        self.set(7, 8, bit(8));
        for i in 9..15 {
            self.set(14 - i, 8, bit(i));
        }
        for i in 0..8 {
            self.set(size - 1 - i, 8, bit(i));
        }
        for i in 8..15 {
            self.set(8, size - 15 + i, bit(i));
        }
        self.set(8, size - 8, true);
    }

    /// Writes the codewords in the zigzag order, masked.
    fn place(&mut self, codewords: &[u8], mask: u32) {
        let size = self.size;
        let mut index = 0;
        let mut right = size - 1;
        while right >= 1 {
            if right == 6 {
                right = 5;
            }
            for step in 0..size {
                for column in [right, right - 1] {
                    let upward = (right + 1) & 2 == 0;
                    let y = if upward { size - 1 - step } else { step };
                    if self.fixed[y * size + column] {
                        continue;
                    }
                    let bit = codewords
                        .get(index / 8)
                        .is_some_and(|byte| (byte >> (7 - index % 8)) & 1 == 1);
                    index += 1;
                    self.dark[y * size + column] = bit != masked(mask, column, y);
                }
            }
            if right < 2 {
                break;
            }
            right -= 2;
        }
    }

    /// How hard the picture is to scan: runs, blocks, finder look-alikes and
    /// balance, as the specification weighs them.
    fn penalty(&self) -> u32 {
        let size = self.size;
        let at = |x: usize, y: usize| self.dark[y * size + x];
        let mut score = 0;
        for transposed in [false, true] {
            for line in 0..size {
                let cell = |i: usize| if transposed { at(line, i) } else { at(i, line) };
                let mut run = 0;
                for i in 0..size {
                    run = if i > 0 && cell(i) == cell(i - 1) {
                        run + 1
                    } else {
                        1
                    };
                    if run == 5 {
                        score += 3;
                    } else if run > 5 {
                        score += 1;
                    }
                }
                for start in 0..size.saturating_sub(10) {
                    let window = (0..11).fold(0u32, |w, i| w << 1 | u32::from(cell(start + i)));
                    if window == 0b101_1101_0000 || window == 0b000_0101_1101 {
                        score += 40;
                    }
                }
            }
        }
        for y in 0..size - 1 {
            for x in 0..size - 1 {
                let c = at(x, y);
                if at(x + 1, y) == c && at(x, y + 1) == c && at(x + 1, y + 1) == c {
                    score += 3;
                }
            }
        }
        let dark = self.dark.iter().filter(|dark| **dark).count();
        let percent = dark * 100 / (size * size);
        score + (percent.abs_diff(50) / 5) as u32 * 10
    }
}

fn alignment(version: usize) -> Vec<usize> {
    match version {
        1 => Vec::new(),
        2..=6 => vec![6, 4 * version + 10],
        _ => vec![6, 2 * version + 8, 4 * version + 10],
    }
}

fn masked(mask: u32, x: usize, y: usize) -> bool {
    match mask {
        0 => (x + y).is_multiple_of(2),
        1 => y.is_multiple_of(2),
        2 => x.is_multiple_of(3),
        3 => (x + y).is_multiple_of(3),
        4 => (x / 3 + y / 2).is_multiple_of(2),
        5 => x * y % 2 + x * y % 3 == 0,
        6 => (x * y % 2 + x * y % 3).is_multiple_of(2),
        _ => ((x + y) % 2 + x * y % 3).is_multiple_of(2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reed_solomon_matches_the_published_example() {
        // "HELLO WORLD" at 1-M, from the standard worked example.
        let data = [
            32, 91, 11, 120, 209, 114, 220, 77, 67, 64, 236, 17, 236, 17, 236, 17,
        ];
        assert_eq!(
            remainder(&data, 10),
            [196, 35, 39, 119, 235, 215, 231, 226, 93, 23]
        );
    }

    #[test]
    fn the_version_grows_with_the_link_and_stops_at_the_limit() {
        assert_eq!(encode(b"hello").map(|code| code.size), Some(21));
        assert_eq!(encode(&[b'a'; 120]).map(|code| code.size), Some(45));
        assert_eq!(encode(&[b'a'; 287]).map(|code| code.size), Some(65));
        assert!(encode(&[b'a'; 288]).is_none());
    }

    /// Writes pictures a scanner can check: `QR_DUMP=dir cargo test`.
    #[test]
    fn dump_for_a_scanner() {
        let Ok(dir) = std::env::var("QR_DUMP") else {
            return;
        };
        for len in [5, 20, 60, 100, 160, 200, 287] {
            let value: String = "https://vrchat.com/home/device?user_code=ABCD-1234&n="
                .chars()
                .cycle()
                .take(len)
                .collect();
            let code = encode(value.as_bytes()).expect("fits");
            let side = code.size + 8;
            let mut picture = format!("P1\n{side} {side}\n");
            for y in 0..side {
                for x in 0..side {
                    let inside = (4..4 + code.size).contains(&x) && (4..4 + code.size).contains(&y);
                    picture.push(if inside && code.dark(x - 4, y - 4) {
                        '1'
                    } else {
                        '0'
                    });
                    picture.push(' ');
                }
                picture.push('\n');
            }
            std::fs::write(format!("{dir}/qr{len}.pbm"), picture).expect("write");
            std::fs::write(format!("{dir}/qr{len}.txt"), value).expect("write");
        }
    }
}
