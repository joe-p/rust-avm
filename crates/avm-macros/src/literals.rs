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
            format!("avm_sdk::Address::from_const_bytes({lit})")
                .parse()
                .expect("valid address expr")
        }
        Err(e) => compile_err(&e),
    }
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
}
