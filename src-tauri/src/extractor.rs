//! Authenticate the complete Windows distribution before extracting a single byte.
use pgp::composed::{Deserializable, DetachedSignature, SignedPublicKey};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Cursor, Read},
    path::Path,
};

pub const BUNDLED: &str = "2026.12.06";
#[cfg(windows)]
pub const ZIP: &str = "yt-dlp_win.zip";
pub const INVALID: &str =
    "Assinatura ou integridade do yt-dlp inválida. A versão anterior foi mantida.";
pub const STORAGE: &str =
    "Não foi possível preparar a atualização. Confira o espaço e as permissões da pasta.";

pub fn valid(s: &str) -> bool {
    s.len() == 10
        && s.bytes().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                c == b'.'
            } else {
                c.is_ascii_digit()
            }
        })
        && ("01"..="12").contains(&&s[5..7])
        && ("01"..="31").contains(&&s[8..])
}

fn signed_hash(list: &[u8], sig: &[u8]) -> Result<String, &'static str> {
    let (key, _) = SignedPublicKey::from_armor_single(&include_bytes!("yt-dlp.asc")[..])
        .map_err(|_| INVALID)?;
    DetachedSignature::from_bytes(sig)
        .and_then(|s| s.verify(&key.primary_key, list))
        .map_err(|_| INVALID)?;
    let mut hashes = std::str::from_utf8(list)
        .map_err(|_| INVALID)?
        .lines()
        .filter_map(|line| line.strip_suffix("  yt-dlp_win.zip"));
    let hash = hashes.next().ok_or(INVALID)?;
    if hashes.next().is_some() || hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(INVALID);
    }
    Ok(hash.to_owned())
}

pub fn unpack(list: &[u8], sig: &[u8], bytes: &[u8], dir: &Path) -> Result<(), &'static str> {
    if signed_hash(list, sig)? != hex::encode(Sha256::digest(bytes)) {
        return Err(INVALID);
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| INVALID)?;
    if zip.len() > 4096 {
        return Err(INVALID);
    }
    let mut total = 0u64;
    for i in 0..zip.len() {
        let member = zip.by_index(i).map_err(|_| INVALID)?;
        let name = member.name().map_err(|_| INVALID)?;
        if member.is_symlink()
            || !(name == "yt-dlp.exe" || name.starts_with("_internal/"))
            || name.contains([':', '\\'])
            || name
                .split('/')
                .any(|part| part == ".." || part == "." || part.ends_with([' ', '.']))
        {
            return Err(INVALID);
        }
        let path = dir.join(member.enclosed_name().ok_or(INVALID)?);
        total = total.checked_add(member.size()).ok_or(INVALID)?;
        if total > 300 * 1024 * 1024 {
            return Err(INVALID);
        }
        if member.is_dir() {
            continue;
        }
        fs::create_dir_all(path.parent().ok_or(INVALID)?).map_err(|_| STORAGE)?;
        let mut f = fs::File::create_new(path).map_err(|_| STORAGE)?;
        let expected = member.size();
        if io::copy(&mut member.take(expected + 1), &mut f).map_err(|_| STORAGE)? != expected {
            return Err(INVALID);
        }
    }
    if !dir.join("yt-dlp.exe").is_file() || !dir.join("_internal").is_dir() {
        return Err(INVALID);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const LIST: &[u8] = include_bytes!("../tests/fixtures/SHA2-256SUMS");
    const SIG: &[u8] = include_bytes!("../tests/fixtures/SHA2-256SUMS.sig");
    #[test]
    fn signed_windows_x64_only() {
        assert_eq!(
            signed_hash(LIST, SIG).unwrap(),
            "838224680e56894d2873fad6441c29a6f52641d96f7ecfd03dd3c799be53a9d7"
        );
        let mut altered = LIST.to_vec();
        altered[0] ^= 1;
        assert!(signed_hash(&altered, SIG).is_err());
        assert!(signed_hash(LIST, &SIG[..10]).is_err());
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(unpack(LIST, SIG, b"corrupt", dir.path()), Err(INVALID));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
        if let Ok(path) = std::env::var("YTM_SIGNED_TEST_ZIP") {
            unpack(LIST, SIG, &fs::read(path).unwrap(), dir.path()).unwrap();
        }
    }
    #[test]
    fn stable_tags_only() {
        assert!(valid(BUNDLED));
        for v in [
            "../evil",
            "2026.12.13-rc1",
            "2026.00.00",
            "2026.12.32",
            "2026.12.1/",
        ] {
            assert!(!valid(v))
        }
    }
}
