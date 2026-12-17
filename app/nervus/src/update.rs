//! New versions: looks at GitHub, checks the signature and puts the new program beside the old one.

use crate::install;
use crate::state::report;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::Win32::Security::Cryptography::*;
use windows_sys::w;

/// `latest/download` is always the newest published release, drafts do not count.
const RELEASES: &str = "https://github.com/synapselabs-space/nervus/releases";
/// Belongs to the private key `Release.ps1` signs with. Only programs signed with it are installed.
const PUBLIC_KEY: &str = "c52057585c3758d490fa77cf585d0910bcfd52b8588f0f54114a2c45a14ffe4942d0e6b09d7a694f881f51307dd701666fc9ade6ee212479c97e6a5ba2b42382";
/// Much larger than Nervus will ever be.
const LARGEST: usize = 60_000_000;
/// Milliseconds until a server counts as silent.
const TIMEOUT: i32 = 15_000;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Update {
    /// Nothing was asked yet.
    #[default]
    Unknown,
    Checking,
    Newest,
    Failed,
    /// This version lies beside the running one and only needs a restart.
    Ready(String),
}

/// What `nervus-update.txt` says, one line each.
struct Offer {
    version: String,
    hash: String,
}

/// Asks for a newer version and fetches it. Takes a few seconds.
pub fn look() -> Update {
    let base = std::env::var("NERVUS_UPDATES").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| RELEASES.into());
    let Some(text) = fetch(&format!("{base}/latest/download/nervus-update.txt"), 1000) else { return Update::Failed };
    let Some(offer) = read(&String::from_utf8_lossy(&text)) else {
        report("looking for updates", "the signature is wrong");
        return Update::Failed;
    };
    if !newer(&offer.version, crate::view::VERSION) {
        return Update::Newest;
    }
    let Some(program) = fetch(&format!("{base}/download/v{}/Nervus-Setup.exe", offer.version), LARGEST) else { return Update::Failed };
    if hash(&program).is_none_or(|h| hex(&h) != offer.hash) {
        report("fetching the update", "the file is damaged");
        return Update::Failed;
    }
    match install::prepare(&program) {
        Ok(()) => Update::Ready(offer.version),
        Err(e) => {
            report("saving the update", e);
            Update::Failed
        }
    }
}

/// Only an offer with a correct signature.
fn read(text: &str) -> Option<Offer> {
    let mut lines = text.lines().map(str::trim);
    let (version, hash, signature) = (lines.next()?, lines.next()?, lines.next()?);
    numbers(version)?;
    signed(format!("nervus {version} {hash}").as_bytes(), &bytes(signature)?).then(|| Offer { version: version.into(), hash: hash.into() })
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let parts: Vec<u32> = version.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    parts.try_into().ok()
}

fn newer(offered: &str, own: &str) -> bool {
    numbers(offered) > numbers(own)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn bytes(hex: &str) -> Option<Vec<u8>> {
    let digits: Vec<u32> = hex.chars().map(|c| c.to_digit(16)).collect::<Option<_>>()?;
    digits.len().is_multiple_of(2).then(|| digits.as_chunks::<2>().0.iter().map(|d| (d[0] << 4 | d[1]) as u8).collect())
}

/// SHA-256
fn hash(data: &[u8]) -> Option<[u8; 32]> {
    let mut sum = [0u8; 32];
    let done = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, data.as_ptr(), data.len() as u32, sum.as_mut_ptr(), 32) };
    (done == 0).then_some(sum)
}

/// ECDSA with the curve P-256
fn signed(data: &[u8], signature: &[u8]) -> bool {
    let (Some(sum), Some(point)) = (hash(data), bytes(PUBLIC_KEY)) else { return false };
    if signature.len() != 64 || point.len() != 64 {
        return false;
    }
    let mut blob = BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes().to_vec();
    blob.extend(32u32.to_le_bytes());
    blob.extend(point);
    unsafe {
        let mut key = null_mut();
        if BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, null_mut(), BCRYPT_ECCPUBLIC_BLOB, &mut key, blob.as_ptr(), blob.len() as u32, 0) != 0 {
            return false;
        }
        let fits = BCryptVerifySignature(key, null(), sum.as_ptr(), 32, signature.as_ptr(), 64, 0) == 0;
        BCryptDestroyKey(key);
        fits
    }
}

/// A handle of WinHTTP that closes itself.
struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Option<Self> {
        (!raw.is_null()).then_some(Self(raw))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// Loads a file of at most `most` bytes. Redirects never lead from https to http.
fn fetch(url: &str, most: usize) -> Option<Vec<u8>> {
    let (secure, rest) = match url.strip_prefix("https://") {
        Some(rest) => (true, rest),
        None => (false, url.strip_prefix("http://")?),
    };
    let (place, path) = rest.split_once('/')?;
    let (host, port) = match place.split_once(':') {
        Some((host, port)) => (host, port.parse().ok()?),
        None => (place, if secure { 443 } else { 80 }),
    };
    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
    unsafe {
        let session = Handle::new(WinHttpOpen(w!("Nervus"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
        WinHttpSetTimeouts(session.0, TIMEOUT, TIMEOUT, TIMEOUT, TIMEOUT);
        let server = Handle::new(WinHttpConnect(session.0, wide(host).as_ptr(), port, 0))?;
        let flags = if secure { WINHTTP_FLAG_SECURE } else { 0 };
        let request = Handle::new(WinHttpOpenRequest(server.0, w!("GET"), wide(&format!("/{path}")).as_ptr(), null(), null(), null(), flags))?;
        let (mut status, mut size) = (0u32, 4u32);
        let answered = WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) != 0
            && WinHttpReceiveResponse(request.0, null_mut()) != 0
            && WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), (&raw mut status).cast(), &mut size, null_mut()) != 0;
        if !answered || status != 200 {
            return None;
        }
        let mut data = Vec::new();
        let mut buffer = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0;
            if WinHttpReadData(request.0, buffer.as_mut_ptr().cast(), buffer.len() as u32, &mut read) == 0 || data.len() + read as usize > most {
                return None;
            }
            if read == 0 {
                return Some(data);
            }
            data.extend_from_slice(&buffer[..read as usize]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_as_numbers() {
        assert!(newer("2.10.0", "2.9.9") && newer("3.0.0", "2.99.99"));
        assert!(!newer("2.1.0", "2.1.0") && !newer("2.0.9", "2.1.0") && !newer("3.0", "2.1.0") && !newer("x.1.1", "2.1.0"));
    }

    /// Asks GitHub: `cargo test -- --ignored --nocapture real_release`. Before a release is published, this version is the newest.
    #[test]
    #[ignore]
    fn real_release() {
        assert_eq!(look(), Update::Newest);
    }

    #[test]
    fn only_our_signature_counts() {
        // Really signed, but for a version nobody would install any more.
        let offer = "0.0.1\n0000000000000000000000000000000000000000000000000000000000000000\n802f95c6aba2cfbdb16ec7148ee1bc23b3f24a2b1c1f44fa929b8568e9ba5e3bbe2f41506ec6d825d97d4d50e32d1808ecc9b6f5c459d553ec134bf44a9c1c7f\n";
        assert_eq!(read(offer).map(|o| o.version).as_deref(), Some("0.0.1"));
        assert!(read(&offer.replacen("0.0.1", "9.0.0", 1)).is_none(), "another version");
        assert!(read(&offer.replacen("0000", "0001", 1)).is_none(), "another file");
        assert!(read("9.0.0\nabc\n").is_none() && read("").is_none());
        assert_eq!(hex(&hash(b"abc").unwrap())[..16], *"ba7816bf8f01cfea");
    }
}
