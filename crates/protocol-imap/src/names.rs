//! Mailbox names in modified UTF-7 (RFC 3501, section 5.1.3).

use base64::{
    Engine,
    alphabet::IMAP_MUTF7,
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
};

const ENGINE: GeneralPurpose = GeneralPurpose::new(
    &IMAP_MUTF7,
    GeneralPurposeConfig::new()
        .with_encode_padding(false)
        .with_decode_padding_mode(DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true),
);

pub fn encode(name: &str) -> String {
    let mut out = String::new();
    let mut other: Vec<u16> = Vec::new();
    let flush = |other: &mut Vec<u16>, out: &mut String| {
        if !other.is_empty() {
            let bytes: Vec<u8> = other.drain(..).flat_map(u16::to_be_bytes).collect();
            out.push('&');
            out.push_str(&ENGINE.encode(bytes));
            out.push('-');
        }
    };
    for c in name.chars() {
        if (' '..='~').contains(&c) {
            flush(&mut other, &mut out);
            out.push(c);
            if c == '&' {
                out.push('-');
            }
        } else {
            other.extend(c.encode_utf16(&mut [0; 2]).iter());
        }
    }
    flush(&mut other, &mut out);
    out
}

/// Names that are not valid are returned unchanged.
pub fn decode(name: &str) -> String {
    let decoded = || {
        let mut out = String::new();
        let mut rest = name;
        while let Some((plain, after)) = rest.split_once('&') {
            out.push_str(plain);
            let (encoded, after) = after.split_once('-')?;
            if encoded.is_empty() {
                out.push('&');
            } else {
                let bytes = ENGINE.decode(encoded).ok()?;
                let units = bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_be_bytes(*pair));
                out.push_str(&String::from_utf16(&units.collect::<Vec<_>>()).ok()?);
            }
            rest = after;
        }
        out.push_str(rest);
        Some(out)
    };
    decoded().unwrap_or_else(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_both_ways() {
        for (name, wire) in [
            ("INBOX", "INBOX"),
            ("Entwürfe", "Entw&APw-rfe"),
            ("R&D", "R&-D"),
            ("日本語", "&ZeVnLIqe-"),
            ("a😀b", "a&2D3eAA-b"),
        ] {
            assert_eq!(encode(name), wire);
            assert_eq!(decode(wire), name);
        }
        assert_eq!(decode("broken &!!"), "broken &!!");
    }
}
