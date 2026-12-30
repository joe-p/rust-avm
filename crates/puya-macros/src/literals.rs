//! Zero-dependency compile-time literal decoders (`hex!`, `base32!`, `base64!`, `address_bytes!`, `address!`).

use proc_macro::{TokenStream, TokenTree};

use crate::sha512_256::sha512_256;

fn compile_err(msg: &str) -> TokenStream {
    let escaped = msg.replace('\\', "\\\\").replace('"', "\\\"");
    format!("compile_error!(\"{escaped}\")")
        .parse()
        .expect("valid compile_error")
}

fn parse_single_str_arg(input: TokenStream, macro_name: &str) -> Result<String, TokenStream> {
    let tokens: Vec<TokenTree> = input.into_iter().collect();
    if tokens.len() != 1 {
        return Err(compile_err(&format!(
            "{macro_name}! expects a single string literal argument"
        )));
    }
    let TokenTree::Literal(lit) = &tokens[0] else {
        return Err(compile_err(&format!(
            "{macro_name}! expects a string literal"
        )));
    };
    let s = lit.to_string();
    if s.starts_with('"') && s.ends_with('"') && s.len() >= 2 {
        Ok(s[1..s.len() - 1].to_string())
    } else {
        Err(compile_err(&format!(
            "{macro_name}! expects a standard double-quoted string literal"
        )))
    }
}

fn format_byte_string_lit(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(3 + bytes.len() * 4);
    out.push_str("b\"");
    for &b in bytes {
        out.push_str(&format!("\\x{b:02x}"));
    }
    out.push('"');
    out
}

pub fn decode_hex(s: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace() && *b != b'_').collect();
    if !clean.len().is_multiple_of(2) {
        return Err("hex string must have an even number of hex digits".to_string());
    }
    let mut out = Vec::with_capacity(clean.len() / 2);
    for pair in clean.as_chunks::<2>().0 {
        let hi = hex_nibble(pair[0]).ok_or_else(|| format!("invalid hex char `{}`", pair[0] as char))?;
        let lo = hex_nibble(pair[1]).ok_or_else(|| format!("invalid hex char `{}`", pair[1] as char))?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn decode_base32(s: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = s
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    let trimmed = clean
        .iter()
        .rposition(|&b| b != b'=')
        .map(|i| &clean[..=i])
        .unwrap_or(&[]);

    let mut out = Vec::with_capacity(trimmed.len() * 5 / 8);
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for &ch in trimmed {
        let val = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'2'..=b'7' => ch - b'2' + 26,
            _ => return Err(format!("invalid base32 character `{}`", ch as char)),
        };
        buffer = (buffer << 5) | u32::from(val);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

pub fn decode_base64(s: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = s
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    let trimmed = clean
        .iter()
        .rposition(|&b| b != b'=')
        .map(|i| &clean[..=i])
        .unwrap_or(&[]);

    let mut out = Vec::with_capacity(trimmed.len() * 3 / 4);
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for &ch in trimmed {
        let val = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a' + 26,
            b'0'..=b'9' => ch - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return Err(format!("invalid base64 character `{}`", ch as char)),
        };
        buffer = (buffer << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

pub fn decode_algorand_address(addr: &str) -> Result<[u8; 32], String> {
    if addr.len() != 58 {
        return Err(format!(
            "Algorand address must be 58 base32 characters, got {}",
            addr.len()
        ));
    }
    let decoded = decode_base32(addr)?;
    if decoded.len() != 36 {
        return Err(format!(
            "decoded Algorand address must be 36 bytes, got {}",
            decoded.len()
        ));
    }
    let mut pubkey = [0u8; 32];
    pubkey.copy_from_slice(&decoded[..32]);
    let checksum = &decoded[32..36];
    let digest = sha512_256(&pubkey);
    if &digest[28..32] != checksum {
        return Err("invalid Algorand address checksum".to_string());
    }
    Ok(pubkey)
}

pub fn expand_hex(input: TokenStream) -> TokenStream {
    let s = match parse_single_str_arg(input, "hex") {
        Ok(s) => s,
        Err(e) => return e,
    };
    match decode_hex(&s) {
        Ok(bytes) => format_byte_string_lit(&bytes).parse().expect("valid byte lit"),
        Err(e) => compile_err(&e),
    }
}

pub fn expand_base32(input: TokenStream) -> TokenStream {
    let s = match parse_single_str_arg(input, "base32") {
        Ok(s) => s,
        Err(e) => return e,
    };
    match decode_base32(&s) {
        Ok(bytes) => format_byte_string_lit(&bytes).parse().expect("valid byte lit"),
        Err(e) => compile_err(&e),
    }
}

pub fn expand_base64(input: TokenStream) -> TokenStream {
    let s = match parse_single_str_arg(input, "base64") {
        Ok(s) => s,
        Err(e) => return e,
    };
    match decode_base64(&s) {
        Ok(bytes) => format_byte_string_lit(&bytes).parse().expect("valid byte lit"),
        Err(e) => compile_err(&e),
    }
}

pub fn expand_address_bytes(input: TokenStream) -> TokenStream {
    let s = match parse_single_str_arg(input, "address_bytes") {
        Ok(s) => s,
        Err(e) => return e,
    };
    match decode_algorand_address(&s) {
        Ok(pubkey) => format_byte_string_lit(&pubkey).parse().expect("valid byte lit"),
        Err(e) => compile_err(&e),
    }
}

pub fn expand_address(input: TokenStream) -> TokenStream {
    let s = match parse_single_str_arg(input, "address") {
        Ok(s) => s,
        Err(e) => return e,
    };
    match decode_algorand_address(&s) {
        Ok(pubkey) => {
            let lit = format_byte_string_lit(&pubkey);
            format!("puya_sdk::Address::from_const_bytes({lit})")
                .parse()
                .expect("valid address expr")
        }
        Err(e) => compile_err(&e),
    }
}

/// Encodes a decimal literal string `s` into big-endian ARC-4 `ufixed<bits>x<m>` bytes.
pub fn encode_ufixed_decimal(s: &str, bits: usize, m: usize) -> Result<Vec<u8>, String> {
    if bits == 0 || bits > 512 || !bits.is_multiple_of(8) {
        return Err(format!(
            "ufixed bit width must be a multiple of 8 in 8..=512, got {bits}"
        ));
    }
    if m == 0 || m > 160 {
        return Err(format!("ufixed decimal places M must be in 1..=160, got {m}"));
    }
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') {
        return Err(format!("invalid unsigned decimal literal `{s}`"));
    }
    let trimmed = trimmed.strip_prefix('+').unwrap_or(trimmed);

    let (mantissa, exp10): (&str, i32) =
        if let Some(pos) = trimmed.find(['e', 'E']) {
            let exp_str = &trimmed[pos + 1..];
            let exp: i32 = exp_str
                .parse()
                .map_err(|_| format!("invalid exponent `{exp_str}` in `{s}`"))?;
            (&trimmed[..pos], exp)
        } else {
            (trimmed, 0)
        };

    let (int_part, frac_part) = match mantissa.split_once('.') {
        Some((i, f)) => {
            if f.contains('.') {
                return Err(format!("multiple decimal points in `{s}`"));
            }
            (i, f)
        }
        None => (mantissa, ""),
    };

    let int_digits: String = int_part.chars().filter(|&c| c != '_').collect();
    let frac_digits: String = frac_part.chars().filter(|&c| c != '_').collect();
    if (int_digits.is_empty() && frac_digits.is_empty())
        || !int_digits.bytes().all(|b| b.is_ascii_digit())
        || !frac_digits.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(format!("invalid decimal digits in `{s}`"));
    }

    let mut digits = String::with_capacity(int_digits.len() + frac_digits.len());
    digits.push_str(&int_digits);
    digits.push_str(&frac_digits);

    let shift: i32 = (m as i32) + exp10 - (frac_digits.len() as i32);
    let scaled: String = if shift < 0 {
        let drop = (-shift) as usize;
        if drop >= digits.len() {
            if digits.bytes().any(|b| b != b'0') {
                return Err(format!(
                    "decimal literal `{s}` exceeds precision M={m}"
                ));
            }
            "0".to_string()
        } else {
            let split_at = digits.len() - drop;
            if digits.as_bytes()[split_at..].iter().any(|&b| b != b'0') {
                return Err(format!(
                    "decimal literal `{s}` exceeds precision M={m}"
                ));
            }
            digits[..split_at].to_string()
        }
    } else if shift > 0 && digits.bytes().any(|b| b != b'0') {
        let mut out = digits;
        for _ in 0..(shift as usize) {
            out.push('0');
        }
        out
    } else {
        digits
    };

    let byte_len = bits / 8;
    let mut bytes = vec![0u8; byte_len];
    for ch in scaled.bytes() {
        let mut carry = u32::from(ch - b'0');
        for slot in bytes.iter_mut().rev() {
            let v = u32::from(*slot) * 10 + carry;
            *slot = (v & 0xff) as u8;
            carry = v >> 8;
        }
        if carry != 0 {
            return Err(format!(
                "decimal literal `{s}` overflows ufixed{bits}x{m}"
            ));
        }
    }
    Ok(bytes)
}

fn parse_ufixed_args(input: TokenStream, macro_name: &str) -> Result<(String, usize, usize), TokenStream> {
    let tokens: Vec<TokenTree> = input.into_iter().collect();
    // Expect `"decimal", BITS, M`
    if tokens.len() != 5 {
        return Err(compile_err(&format!(
            "{macro_name}! expects `(\"decimal\", BITS, M)`"
        )));
    }
    let TokenTree::Literal(dec_lit) = &tokens[0] else {
        return Err(compile_err(&format!("{macro_name}! first argument must be a string literal")));
    };
    let dec_s = dec_lit.to_string();
    if !(dec_s.starts_with('"') && dec_s.ends_with('"') && dec_s.len() >= 2) {
        return Err(compile_err(&format!("{macro_name}! first argument must be a double-quoted string")));
    }
    let dec = dec_s[1..dec_s.len() - 1].to_string();

    let bits: usize = tokens[2]
        .to_string()
        .parse()
        .map_err(|_| compile_err(&format!("{macro_name}! BITS must be an integer literal")))?;
    let m: usize = tokens[4]
        .to_string()
        .parse()
        .map_err(|_| compile_err(&format!("{macro_name}! M must be an integer literal")))?;
    Ok((dec, bits, m))
}

pub fn expand_ufixed_bytes(input: TokenStream) -> TokenStream {
    let (dec, bits, m) = match parse_ufixed_args(input, "ufixed_bytes") {
        Ok(v) => v,
        Err(e) => return e,
    };
    match encode_ufixed_decimal(&dec, bits, m) {
        Ok(bytes) => format_byte_string_lit(&bytes).parse().expect("valid byte lit"),
        Err(e) => compile_err(&e),
    }
}

pub fn expand_ufixed(input: TokenStream) -> TokenStream {
    let (dec, bits, m) = match parse_ufixed_args(input, "ufixed") {
        Ok(v) => v,
        Err(e) => return e,
    };
    match encode_ufixed_decimal(&dec, bits, m) {
        Ok(bytes) => {
            let lit = format_byte_string_lit(&bytes);
            format!("puya_sdk::arc4::UFixed::<{bits}, {m}>::from_const_bytes({lit})")
                .parse()
                .expect("valid ufixed expr")
        }
        Err(e) => compile_err(&e),
    }
}

pub fn expand_logicsig_address(input: TokenStream) -> TokenStream {
    let tokens: Vec<TokenTree> = input.into_iter().collect();
    let bytes = if tokens.len() == 3
        && let TokenTree::Ident(id) = &tokens[0]
        && matches!(&tokens[1], TokenTree::Punct(p) if p.as_char() == '=')
    {
        let lit_s = match &tokens[2] {
            TokenTree::Literal(l) => {
                let raw = l.to_string();
                if raw.starts_with('"') && raw.ends_with('"') && raw.len() >= 2 {
                    raw[1..raw.len() - 1].to_string()
                } else {
                    return compile_err("logicsig_address! expects a string literal");
                }
            }
            _ => return compile_err("logicsig_address! expects a string literal"),
        };
        match id.to_string().as_str() {
            "hex" => match decode_hex(&lit_s) {
                Ok(b) => b,
                Err(e) => return compile_err(&format!("logicsig_address!: {e}")),
            },
            "base64" => match decode_base64(&lit_s) {
                Ok(b) => b,
                Err(e) => return compile_err(&format!("logicsig_address!: {e}")),
            },
            other => {
                return compile_err(&format!(
                    "logicsig_address!: unknown format `{other}` (expected `hex` or `base64`)"
                ));
            }
        }
    } else if tokens.len() == 1 {
        let lit_s = match &tokens[0] {
            TokenTree::Literal(l) => {
                let raw = l.to_string();
                if raw.starts_with('"') && raw.ends_with('"') && raw.len() >= 2 {
                    raw[1..raw.len() - 1].to_string()
                } else {
                    return compile_err("logicsig_address! expects a hex string literal");
                }
            }
            _ => return compile_err("logicsig_address! expects a hex string literal"),
        };
        match decode_hex(&lit_s) {
            Ok(b) => b,
            Err(e) => return compile_err(&format!("logicsig_address!: {e}")),
        }
    } else {
        return compile_err(
            "logicsig_address! expects a hex string literal or `base64 = \"...\"`",
        );
    };

    let mut preimage = Vec::with_capacity(7 + bytes.len());
    preimage.extend_from_slice(b"Program");
    preimage.extend_from_slice(&bytes);
    let digest = sha512_256(&preimage);
    let lit = format_byte_string_lit(&digest);
    format!("puya_sdk::Address::from_bytes_unchecked(puya_sdk::Bytes::from_slice({lit}))")
        .parse()
        .expect("valid logicsig_address expansion")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_hex_base32_base64_and_algorand_address() {
        assert_eq!(decode_hex("deadBEEF").unwrap(), vec![0xde, 0xad, 0xbe, 0xef]);
        assert_eq!(decode_base32("MZXW6YTBOI======").unwrap(), b"foobar");
        assert_eq!(decode_base64("SGVsbG8=").unwrap(), b"Hello");
        // Zero address (all 0x00 bytes)
        let zero_addr = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAY5HFKQ";
        assert_eq!(decode_algorand_address(zero_addr).unwrap(), [0u8; 32]);
        // Standard Puya test address
        let puya_addr = "VCMJKWOY5P5P7SKMZFFOCEROPJCZOTIJMNIYNUCKH7LRO45JMJP6UYBIJA";
        assert!(decode_algorand_address(puya_addr).is_ok());
    }

    #[test]
    fn encodes_ufixed_decimal_literals() {
        assert_eq!(
            encode_ufixed_decimal("145.6853943940", 64, 10).unwrap(),
            1456853943940u64.to_be_bytes().to_vec()
        );
        assert_eq!(
            encode_ufixed_decimal("1e3", 64, 10).unwrap(),
            10_000_000_000_000u64.to_be_bytes().to_vec()
        );
        assert_eq!(
            encode_ufixed_decimal("1E-9", 64, 10).unwrap(),
            10u64.to_be_bytes().to_vec()
        );
        assert_eq!(
            encode_ufixed_decimal("1844674407.3709551615", 64, 10).unwrap(),
            u64::MAX.to_be_bytes().to_vec()
        );
        assert_eq!(
            encode_ufixed_decimal("0.01", 496, 10).unwrap(),
            {
                let mut expected = vec![0u8; 62];
                expected[54..62].copy_from_slice(&100_000_000u64.to_be_bytes());
                expected
            }
        );
        assert!(encode_ufixed_decimal("0.00000000001", 64, 10).is_err());
        assert!(encode_ufixed_decimal("1844674407.3709551616", 64, 10).is_err());
    }
}
