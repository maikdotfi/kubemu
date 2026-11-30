//! RFC 4648 base64: the standard alphabet with padding, as Go's JSON
//! encodes `[]byte` (Secret `data`, ConfigMap `binaryData`), and the URL
//! alphabet without padding (continue tokens, JWTs).

const STD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn enc(data: &[u8], alphabet: &[u8; 64], pad: bool) -> String {
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            out.push(alphabet[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
        if pad {
            for _ in chunk.len()..3 {
                out.push('=');
            }
        }
    }
    out
}

fn dec(s: &str, alphabet: &[u8; 64]) -> Option<Vec<u8>> {
    let s = s.trim_end_matches('=');
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes() {
        let v = alphabet.iter().position(|&b| b == c)? as u32;
        acc = acc << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// Standard alphabet, padded.
pub fn encode(data: &[u8]) -> String {
    enc(data, STD, true)
}

/// Standard alphabet; padding optional.
pub fn decode(s: &str) -> Option<Vec<u8>> {
    dec(s, STD)
}

/// URL alphabet, unpadded.
pub fn encode_url(data: &[u8]) -> String {
    enc(data, URL, false)
}

/// URL alphabet; padding optional.
pub fn decode_url(s: &str) -> Option<Vec<u8>> {
    dec(s, URL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_rfc4648() {
        for (raw, std, url) in [
            ("", "", ""),
            ("f", "Zg==", "Zg"),
            ("fo", "Zm8=", "Zm8"),
            ("foo", "Zm9v", "Zm9v"),
            ("foob", "Zm9vYg==", "Zm9vYg"),
            ("\u{fb}\u{ff}", "w7vDvw==", "w7vDvw"),
        ] {
            assert_eq!(encode(raw.as_bytes()), std);
            assert_eq!(encode_url(raw.as_bytes()), url);
            assert_eq!(decode(std).unwrap(), raw.as_bytes());
            assert_eq!(decode_url(url).unwrap(), raw.as_bytes());
        }
        assert_eq!(encode(&[0xfb, 0xff]), "+/8=");
        assert_eq!(encode_url(&[0xfb, 0xff]), "-_8");
        assert!(decode("a-b").is_none());
    }
}
