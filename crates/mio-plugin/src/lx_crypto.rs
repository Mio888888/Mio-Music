//! Byte-level helpers behind `lx.utils` (LX custom source API): AES, raw RSA, random bytes,
//! zlib deflate and MD5 of bytes. Every function takes and returns plain bytes; the JS side
//! moves them across the bridge as base64.
use aes::cipher::{BlockEncrypt, KeyInit, generic_array::GenericArray};
use md5::{Digest, Md5};
use num_bigint::BigUint;
use std::io::Write;

/// Largest buffer any helper accepts or produces.
const LIMIT: usize = 8 * 1024 * 1024;

fn encrypt_blocks<C: BlockEncrypt + KeyInit>(
    key: &[u8],
    iv: Option<&[u8]>,
    data: &[u8],
) -> Result<Vec<u8>, String> {
    let cipher = C::new_from_slice(key).map_err(|_| "无效的 AES 密钥长度")?;
    let pad = 16 - data.len() % 16;
    let mut buf = data.to_vec();
    buf.extend(std::iter::repeat_n(pad as u8, pad));
    let mut prev: [u8; 16] = match iv {
        Some(iv) => iv.try_into().map_err(|_| "无效的 AES iv 长度")?,
        None => [0; 16],
    };
    for block in buf.chunks_exact_mut(16) {
        if iv.is_some() {
            for (byte, mask) in block.iter_mut().zip(prev) {
                *byte ^= mask;
            }
        }
        cipher.encrypt_block(GenericArray::from_mut_slice(block));
        prev.copy_from_slice(block);
    }
    Ok(buf)
}

/// Node's `createCipheriv(mode, key, iv)` with PKCS#7 padding, for `aes-{128,192,256}-{cbc,ecb}`.
pub fn aes_encrypt(data: &[u8], mode: &str, key: &[u8], iv: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() > LIMIT {
        return Err("数据过大".into());
    }
    let (bits, kind) = mode
        .strip_prefix("aes-")
        .and_then(|rest| rest.split_once('-'))
        .ok_or("不支持的 AES 模式")?;
    let iv = match kind {
        "cbc" => Some(iv),
        "ecb" => None,
        _ => return Err("不支持的 AES 模式".into()),
    };
    match bits {
        "128" => encrypt_blocks::<aes::Aes128>(key, iv, data),
        "192" => encrypt_blocks::<aes::Aes192>(key, iv, data),
        "256" => encrypt_blocks::<aes::Aes256>(key, iv, data),
        _ => Err("不支持的 AES 模式".into()),
    }
}

/// Reads the INTEGER values of a DER structure in document order, looking inside SEQUENCEs and
/// BIT STRINGs (so both `BEGIN PUBLIC KEY` and `BEGIN RSA PUBLIC KEY` keys work).
fn der_integers(der: &[u8], out: &mut Vec<BigUint>, depth: u8) -> Option<()> {
    if depth > 6 {
        return None;
    }
    let mut at = 0;
    while at < der.len() {
        let tag = *der.get(at)?;
        let first = *der.get(at + 1)? as usize;
        let (len, header) = if first < 0x80 {
            (first, 2)
        } else {
            let count = first & 0x7f;
            if count == 0 || count > 4 {
                return None;
            }
            let bytes = der.get(at + 2..at + 2 + count)?;
            (
                bytes.iter().fold(0usize, |n, b| (n << 8) | *b as usize),
                2 + count,
            )
        };
        let body = der.get(at + header..at + header + len)?;
        match tag {
            0x30 => der_integers(body, out, depth + 1)?,
            0x03 => der_integers(body.get(1..)?, out, depth + 1)?,
            0x02 => out.push(BigUint::from_bytes_be(body)),
            _ => {}
        }
        at += header + len;
    }
    Some(())
}

/// `publicEncrypt` with `RSA_NO_PADDING`: the message, left-padded with zeros to the modulus
/// size, raised to the public exponent. `pem` is a PEM public key.
pub fn rsa_encrypt(data: &[u8], pem: &str) -> Result<Vec<u8>, String> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let body: String = pem
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .flat_map(str::chars)
        .filter(|c| !c.is_whitespace())
        .collect();
    let der = STANDARD.decode(body).map_err(|_| "无效的 RSA 公钥")?;
    let mut numbers = Vec::new();
    der_integers(&der, &mut numbers, 0).ok_or("无效的 RSA 公钥")?;
    let [modulus, exponent] = <[BigUint; 2]>::try_from(numbers).map_err(|_| "无效的 RSA 公钥")?;
    let size = modulus.bits().div_ceil(8) as usize;
    if size == 0 || data.len() > size {
        return Err("RSA 数据长度超过密钥长度".into());
    }
    let message = BigUint::from_bytes_be(data);
    if message >= modulus {
        return Err("RSA 数据大于模数".into());
    }
    let mut out = message.modpow(&exponent, &modulus).to_bytes_be();
    let mut padded = vec![0u8; size.saturating_sub(out.len())];
    padded.append(&mut out);
    Ok(padded)
}

pub fn random_bytes(count: usize) -> Result<Vec<u8>, String> {
    if count > 65536 {
        return Err("随机字节数过大".into());
    }
    let mut bytes = vec![0u8; count];
    getrandom::fill(&mut bytes).map_err(|_| "无法生成随机字节")?;
    Ok(bytes)
}

pub fn zlib_deflate(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() > LIMIT {
        return Err("数据过大".into());
    }
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(data).map_err(|_| "压缩失败")?;
    let out = encoder.finish().map_err(|_| "压缩失败")?;
    if out.len() > LIMIT {
        return Err("压缩结果过大".into());
    }
    Ok(out)
}

pub fn md5_bytes(data: &[u8]) -> String {
    format!("{:x}", Md5::digest(data))
}
