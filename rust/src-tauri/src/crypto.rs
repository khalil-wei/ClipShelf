#[cfg(target_os = "windows")]
use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
#[cfg(target_os = "windows")]
use base64::{engine::general_purpose::STANDARD, Engine};
#[cfg(target_os = "windows")]
use std::{fs, path::Path};

#[cfg(target_os = "windows")]
#[repr(C)]
struct Blob {
    len: u32,
    data: *mut u8,
}
#[cfg(target_os = "windows")]
#[link(name = "crypt32")]
unsafe extern "system" {
    fn CryptProtectData(
        input: *const Blob,
        description: *const u16,
        entropy: *const Blob,
        reserved: usize,
        prompt: usize,
        flags: u32,
        output: *mut Blob,
    ) -> i32;
    fn CryptUnprotectData(
        input: *const Blob,
        description: usize,
        entropy: *const Blob,
        reserved: usize,
        prompt: usize,
        flags: u32,
        output: *mut Blob,
    ) -> i32;
}
#[cfg(target_os = "windows")]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn LocalFree(memory: *mut u8) -> usize;
}

#[cfg(target_os = "windows")]
fn dpapi(bytes: &[u8], protect: bool) -> Result<Vec<u8>, String> {
    let len = u32::try_from(bytes.len()).map_err(|_| "加密数据过大")?;
    let input = Blob {
        len,
        data: bytes.as_ptr().cast_mut(),
    };
    let mut output = Blob {
        len: 0,
        data: std::ptr::null_mut(),
    };
    // 不允许系统弹出凭据 UI；DPAPI 失败必须中止，不能降级明文。
    let ok = unsafe {
        if protect {
            CryptProtectData(
                &input,
                std::ptr::null(),
                std::ptr::null(),
                0,
                0,
                1,
                &mut output,
            )
        } else {
            CryptUnprotectData(&input, 0, std::ptr::null(), 0, 0, 1, &mut output)
        }
    };
    if ok == 0 {
        return Err("Windows 本地加解密失败，已保留原文件".into());
    }
    let result = unsafe { std::slice::from_raw_parts(output.data, output.len as usize).to_vec() };
    unsafe {
        std::ptr::write_bytes(output.data, 0, output.len as usize);
        LocalFree(output.data);
    }
    Ok(result)
}

#[cfg(target_os = "windows")]
pub fn encrypt(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut output = b"CSRS01".to_vec();
    output.extend(dpapi(bytes, true)?);
    Ok(output)
}

#[cfg(target_os = "windows")]
pub fn decrypt(bytes: &[u8]) -> Result<Vec<u8>, String> {
    dpapi(
        bytes
            .strip_prefix(b"CSRS01")
            .ok_or("历史格式不支持，已保留原文件")?,
        false,
    )
}

#[cfg(target_os = "windows")]
pub struct LegacyCodec {
    key: Vec<u8>,
}
#[cfg(target_os = "windows")]
impl Drop for LegacyCodec {
    fn drop(&mut self) {
        self.key.fill(0);
    }
}
#[cfg(target_os = "windows")]
impl LegacyCodec {
    pub fn open(directory: &Path) -> Result<Self, String> {
        let bytes =
            fs::read(directory.join("Local State")).map_err(|_| "旧版密钥文件缺失，无法导入")?;
        let state: serde_json::Value =
            crate::utf16::legacy_json(&bytes).map_err(|_| "旧版密钥文件无效")?;
        let encoded = state
            .get("os_crypt")
            .and_then(|v| v.get("encrypted_key"))
            .and_then(|v| v.as_str())
            .ok_or("旧版密钥缺失")?;
        let wrapped = STANDARD.decode(encoded).map_err(|_| "旧版密钥编码无效")?;
        let key = dpapi(
            wrapped.strip_prefix(b"DPAPI").ok_or("旧版密钥格式不支持")?,
            false,
        )?;
        if key.len() != 32 {
            return Err("旧版密钥长度无效".into());
        }
        Ok(Self { key })
    }
    pub fn decrypt(&self, bytes: &[u8]) -> Result<Vec<u8>, String> {
        // Electron 42 的 v10 为 nonce + 密文 + tag，DPAPI 只保护 Local State 的密钥。
        if bytes.len() < 31 || !bytes.starts_with(b"v10") {
            return Err("旧版密文格式不支持".into());
        }
        Aes256Gcm::new_from_slice(&self.key)
            .map_err(|_| "旧版密钥无效")?
            .decrypt(Nonce::from_slice(&bytes[3..15]), &bytes[15..])
            .map_err(|_| "旧版密文认证失败，已保留原文件".into())
    }
}

#[cfg(target_os = "macos")]
pub use macos::{decrypt, encrypt};

#[cfg(target_os = "macos")]
mod macos {
    use aes_gcm::{
        aead::{rand_core::RngCore, Aead, OsRng},
        Aes256Gcm, KeyInit, Nonce,
    };
    #[cfg(not(test))]
    use security_framework::os::macos::keychain::SecKeychain;
    use std::sync::OnceLock;
    #[cfg(not(test))]
    use zeroize::Zeroizing;

    const HEADER: &[u8] = b"CSMAC1";
    const NONCE_LEN: usize = 12;
    const TAG_LEN: usize = 16;
    static CIPHER: OnceLock<Aes256Gcm> = OnceLock::new();

    #[cfg(not(test))]
    fn keychain_cipher(create: bool) -> Result<Aes256Gcm, String> {
        const SERVICE: &str = "io.github.clipshelf.desktop";
        const ACCOUNT: &str = "history-v1";
        const ITEM_NOT_FOUND: i32 = -25300;
        const DUPLICATE_ITEM: i32 = -25299;
        const UNAVAILABLE: &str = "无法读取 macOS 钥匙串中的历史密钥，已保留原文件";

        let keychain = SecKeychain::default().map_err(|_| UNAVAILABLE)?;
        let password = match keychain.find_generic_password(SERVICE, ACCOUNT) {
            Ok((password, _)) => password,
            Err(error) if create && error.code() == ITEM_NOT_FOUND => {
                let mut key = Zeroizing::new([0; 32]);
                OsRng
                    .try_fill_bytes(key.as_mut())
                    .map_err(|_| "无法生成历史密钥")?;
                // 并发首次保存可能已有另一个进程写入密钥，必须读取已有值，不能替换。
                match keychain.add_generic_password(SERVICE, ACCOUNT, key.as_ref()) {
                    Ok(()) => {
                        return Aes256Gcm::new_from_slice(key.as_ref())
                            .map_err(|_| UNAVAILABLE.into())
                    }
                    Err(error) if error.code() == DUPLICATE_ITEM => {}
                    Err(_) => return Err("无法在 macOS 钥匙串中保存历史密钥".into()),
                }
                keychain
                    .find_generic_password(SERVICE, ACCOUNT)
                    .map_err(|_| UNAVAILABLE)?
                    .0
            }
            Err(_) => return Err(UNAVAILABLE.into()),
        };
        Aes256Gcm::new_from_slice(password.as_ref()).map_err(|_| UNAVAILABLE.into())
    }

    #[cfg(test)]
    fn keychain_cipher(_: bool) -> Result<Aes256Gcm, String> {
        // 单元测试使用合成密钥，避免读取或写入执行测试的用户钥匙串。
        Ok(Aes256Gcm::new_from_slice(&[0x42; 32]).unwrap())
    }

    fn cipher(create: bool) -> Result<&'static Aes256Gcm, String> {
        if let Some(cipher) = CIPHER.get() {
            return Ok(cipher);
        }
        let cipher = keychain_cipher(create)?;
        Ok(CIPHER.get_or_init(|| cipher))
    }

    pub fn encrypt(bytes: &[u8]) -> Result<Vec<u8>, String> {
        let mut nonce = [0; NONCE_LEN];
        OsRng
            .try_fill_bytes(&mut nonce)
            .map_err(|_| "无法生成加密随机数")?;
        let ciphertext = cipher(true)?
            .encrypt(Nonce::from_slice(&nonce), bytes)
            .map_err(|_| "历史加密失败，已保留原文件")?;
        let mut output = Vec::with_capacity(HEADER.len() + NONCE_LEN + ciphertext.len());
        output.extend_from_slice(HEADER);
        output.extend_from_slice(&nonce);
        output.extend_from_slice(&ciphertext);
        Ok(output)
    }

    pub fn decrypt(bytes: &[u8]) -> Result<Vec<u8>, String> {
        let body = bytes
            .strip_prefix(HEADER)
            .filter(|body| body.len() >= NONCE_LEN + TAG_LEN)
            .ok_or("历史格式不支持，已保留原文件")?;
        let (nonce, ciphertext) = body.split_at(NONCE_LEN);
        // 解密时钥匙串缺失须报错，否则新密钥会让现有历史永久无法读取。
        cipher(false)?
            .decrypt(Nonce::from_slice(nonce), ciphertext)
            .map_err(|_| "历史密文认证失败，已保留原文件".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn account_encryption_authenticates_and_roundtrips() {
        let data = "合成数据 student@example.com".as_bytes();
        let encoded = encrypt(data).unwrap();
        assert_ne!(encoded, data);
        assert_eq!(decrypt(&encoded).unwrap(), data);
        let mut damaged = encoded;
        *damaged.last_mut().unwrap() ^= 1;
        assert!(decrypt(&damaged).is_err());
        assert!(decrypt(b"plain").is_err());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_encryption_uses_fresh_nonces_and_accepts_empty_data() {
        let first = encrypt(b"").unwrap();
        let second = encrypt(b"").unwrap();
        assert_ne!(first, second);
        assert_eq!(decrypt(&first).unwrap(), b"");
        assert!(decrypt(&first[..first.len() - 1]).is_err());
    }
}
