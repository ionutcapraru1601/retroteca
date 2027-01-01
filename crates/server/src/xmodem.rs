//! Trimiterea unui fișier prin XMODEM (sumă sau CRC), pentru terminalele de C64 și cele moderne.

pub const SOH: u8 = 1;
pub const EOT: u8 = 4;
pub const ACK: u8 = 6;
pub const NAK: u8 = 21;
pub const CAN: u8 = 24;

pub fn crc(d: &[u8]) -> u16 {
    d.iter().fold(0u16, |mut c, b| {
        c ^= (*b as u16) << 8;
        for _ in 0..8 {
            c = if c & 0x8000 != 0 { c << 1 ^ 0x1021 } else { c << 1 };
        }
        c
    })
}

/// Blocul `n` (de la 0) al fișierului, completat cu 0x1A.
pub fn block(data: &[u8], n: usize, with_crc: bool) -> Option<Vec<u8>> {
    let part = data.get(n * 128..).filter(|p| !p.is_empty())?;
    let mut d = part[..part.len().min(128)].to_vec();
    d.resize(128, 0x1A);
    let id = (n + 1) as u8;
    let mut b = vec![SOH, id, !id];
    b.extend(&d);
    if with_crc {
        b.extend(crc(&d).to_be_bytes());
    } else {
        b.push(d.iter().fold(0u8, |a, x| a.wrapping_add(*x)));
    }
    Some(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks() {
        assert_eq!(crc(b"123456789"), 0x31C3);
        let b = block(&[7; 130], 1, false).unwrap();
        assert_eq!((b.len(), b[1], b[2], b[3], b[5]), (132, 2, 253, 7, 0x1A));
        assert!(block(&[7; 128], 1, true).is_none());
    }
}
