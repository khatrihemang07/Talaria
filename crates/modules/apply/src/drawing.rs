//! Pictures of the Sandbox's invented pages, drawn as they are needed: a two-colour lossless WebP,
//! small enough to write by hand.

const WIDTH: u32 = 240;
const HEIGHT: u32 = 150;
const PAPER: [u8; 3] = [246, 246, 244];
const INK: [u8; 3] = [52, 64, 84];

/// Bits as WebP's lossless form packs them: lowest first.
#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    used: u32,
}

impl Bits {
    fn put(&mut self, value: u32, count: u32) {
        for bit in 0..count {
            if self.used.is_multiple_of(8) {
                self.bytes.push(0);
            }
            if value >> bit & 1 == 1
                && let Some(last) = self.bytes.last_mut()
            {
                *last |= 1 << (self.used % 8);
            }
            self.used += 1;
        }
    }

    /// A prefix code of one or two symbols, lower first; its codes are no bits, or one.
    fn code(&mut self, symbols: &[u8]) {
        self.put(1, 1);
        self.put(u32::from(symbols.len() == 2), 1);
        self.put(1, 1);
        for symbol in symbols {
            self.put(u32::from(*symbol), 8);
        }
    }
}

/// Whether a point of an invented form is inked: a heading, four boxes of which `filled` hold
/// something, and a button, solid once `pressed`.
fn ink(x: u32, y: u32, kind: u32, filled: u32, pressed: bool) -> bool {
    let edge = |left: u32, top: u32, wide: u32, high: u32| {
        (left..left + wide).contains(&x)
            && (top..top + high).contains(&y)
            && (x == left || x + 1 == left + wide || y == top || y + 1 == top + high)
    };
    let solid = |left: u32, top: u32, wide: u32, high: u32| {
        (left..left + wide).contains(&x) && (top..top + high).contains(&y)
    };
    solid(16, 10, 60 + kind % 5 * 24, 8)
        || (0..4).any(|n| {
            let top = 32 + n * 22;
            edge(16, top, 208, 16) || n < filled && solid(22, top + 6, 50 + n * 37 % 90, 4)
        })
        || edge(16, 126, 64, 14)
        || pressed && solid(16, 126, 64, 14)
}

/// A picture of an invented page, as WebP.
pub(crate) fn page(kind: u32, filled: u32, pressed: bool) -> Vec<u8> {
    let mut bits = Bits::default();
    bits.put(WIDTH - 1, 14);
    bits.put(HEIGHT - 1, 14);
    // No alpha, version 0, no transform, no colour cache, one set of codes.
    bits.put(0, 7);
    // Green, red and blue take one bit a pixel: 1 for the higher of the two.
    for channel in [1, 0, 2] {
        bits.code(&[INK[channel], PAPER[channel]]);
    }
    bits.code(&[255]);
    bits.code(&[0]);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let paper = u32::from(!ink(x, y, kind, filled, pressed));
            for _ in 0..3 {
                bits.put(paper, 1);
            }
        }
    }
    let mut data = vec![0x2f];
    data.append(&mut bits.bytes);
    let length = u32::try_from(data.len()).unwrap_or_default();
    if data.len() % 2 == 1 {
        data.push(0);
    }
    let whole = u32::try_from(data.len() + 12).unwrap_or_default();
    let mut file = b"RIFF".to_vec();
    file.extend(whole.to_le_bytes());
    file.extend(b"WEBPVP8L");
    file.extend(length.to_le_bytes());
    file.append(&mut data);
    file
}
