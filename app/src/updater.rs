// Pure-Rust delta byte-patch updater using Windows WinHTTP (native TLS 1.2/1.3).
// Compares 4 KB block SHA-256 hashes against the latest GitHub release and
// uses HTTP Range when practical, verifying the final executable before installation.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::null_mut;

use crate::win::wide;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UpdateChannel {
    Nightly,
    Releases,
}

impl UpdateChannel {
    pub fn label(self) -> &'static str {
        match self {
            UpdateChannel::Nightly => "nightly",
            UpdateChannel::Releases => "releases",
        }
    }

    fn path(self) -> &'static str {
        match self {
            UpdateChannel::Nightly => "/repos/fadhlanel/UnThinkingChess/releases/tags/nightly",
            UpdateChannel::Releases => "/repos/fadhlanel/UnThinkingChess/releases/latest",
        }
    }
}

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BLOCK_SIZE: usize = 4096;
const REPO_HOST: &str = "api.github.com";

fn version(s: &str) -> Result<[u32; 3], String> {
    let mut parts = s.strip_prefix('v').unwrap_or(s).split('.');
    let mut result = [0; 3];
    for n in &mut result {
        let p = parts.next().unwrap_or("");
        if !p.bytes().all(|b| b.is_ascii_digit()) {
            return Err("Invalid release version".into());
        }
        *n = p.parse().map_err(|_| "Invalid release version")?;
    }
    if parts.next().is_some() { return Err("Invalid release version".into()); }
    Ok(result)
}

/* ---------- minimal SHA-256 (FIPS 180-4) ---------- */

const K256: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in msg.chunks_exact(64) {
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K256[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0xF) as usize] as char);
    }
    s
}

pub fn hex_decode(s: &str) -> Option<[u8; 32]> {
    let b = s.trim().as_bytes();
    if b.len() != 64 { return None; }
    let mut out = [0u8; 32];
    for i in 0..32 {
        let hi = (b[i * 2] as char).to_digit(16)?;
        let lo = (b[i * 2 + 1] as char).to_digit(16)?;
        out[i] = ((hi << 4) | lo) as u8;
    }
    Some(out)
}

/* ---------- block manifest format ---------- */
// Line 1: version=<ver> size=<bytes> block=<4096> sha256=<full_hex>
// Lines 2+: <chunk_sha256_hex>

pub struct BlockManifest {
    pub version: String,
    pub total_size: usize,
    pub block_size: usize,
    pub full_hash: [u8; 32],
    pub blocks: Vec<[u8; 32]>,
}

pub fn generate_blocks_manifest(exe_path: &Path, version: &str) -> Result<String, String> {
    let data = std::fs::read(exe_path).map_err(|e| format!("read exe: {e}"))?;
    let full = sha256(&data);
    let mut out = format!(
        "version={} size={} block={} sha256={}\n",
        version,
        data.len(),
        BLOCK_SIZE,
        hex_encode(&full)
    );
    for chunk in data.chunks(BLOCK_SIZE) {
        out.push_str(&hex_encode(&sha256(chunk)));
        out.push('\n');
    }
    Ok(out)
}

pub fn parse_blocks_manifest(text: &str) -> Option<BlockManifest> {
    let mut lines = text.lines();
    let header = lines.next()?;
    let mut version = String::new();
    let mut total_size = 0usize;
    let mut block_size = BLOCK_SIZE;
    let mut full_hash = None;
    for tok in header.split_whitespace() {
        if let Some(v) = tok.strip_prefix("version=") {
            version = v.to_string();
        } else if let Some(v) = tok.strip_prefix("size=") {
            total_size = v.parse().ok()?;
        } else if let Some(v) = tok.strip_prefix("block=") {
            block_size = v.parse().ok()?;
        } else if let Some(v) = tok.strip_prefix("sha256=") {
            full_hash = hex_decode(v);
        }
    }
    let full_hash = full_hash?;
    if total_size == 0 || total_size > 128 * 1024 * 1024 || block_size != BLOCK_SIZE {
        return None;
    }
    let mut blocks = Vec::new();
    for l in lines {
        let t = l.trim();
        if t.is_empty() { continue; }
        blocks.push(hex_decode(t)?);
    }
    let expected = (total_size + block_size - 1) / block_size;
    if blocks.len() != expected {
        return None;
    }
    Some(BlockManifest { version, total_size, block_size, full_hash, blocks })
}

/* ---------- WinHTTP HTTPS client (native TLS, supports Range) ---------- */

#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(agent: *const u16, access_type: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> *mut c_void;
    fn WinHttpSetTimeouts(session: *mut c_void, resolve: i32, connect: i32, send: i32, receive: i32) -> i32;
    fn WinHttpConnect(session: *mut c_void, host: *const u16, port: u16, reserved: u32) -> *mut c_void;
    fn WinHttpOpenRequest(
        conn: *mut c_void, verb: *const u16, obj: *const u16, ver: *const u16,
        ref_: *const u16, accept: *const *const u16, flags: u32,
    ) -> *mut c_void;
    fn WinHttpSendRequest(
        req: *mut c_void, headers: *const u16, headers_len: u32,
        opt: *mut c_void, opt_len: u32, total_len: u32, ctx: usize,
    ) -> i32;
    fn WinHttpReceiveResponse(req: *mut c_void, reserved: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(
        req: *mut c_void, info_level: u32, name: *const u16,
        buf: *mut c_void, buf_len: *mut u32, index: *mut u32,
    ) -> i32;
    fn WinHttpQueryDataAvailable(req: *mut c_void, bytes_avail: *mut u32) -> i32;
    fn WinHttpReadData(req: *mut c_void, buf: *mut c_void, to_read: u32, read: *mut u32) -> i32;
    fn WinHttpCloseHandle(h: *mut c_void) -> i32;
}

const WINHTTP_FLAG_SECURE: u32 = 0x00800000;
const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x20000000;

fn parse_https_url(url: &str) -> Option<(String, u16, String)> {
    let rest = url.strip_prefix("https://")?;
    let (host_port, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match host_port.find(':') {
        Some(i) => (&host_port[..i], host_port[i + 1..].parse::<u16>().ok()?),
        None => (host_port, 443),
    };
    Some((host.to_string(), port, path.to_string()))
}

fn http_get(url: &str, range: Option<(usize, usize)>) -> Result<(u32, Vec<u8>), String> {
    let (host, port, path) = parse_https_url(url).ok_or_else(|| "invalid URL".to_string())?;
    unsafe {
        let sess = WinHttpOpen(wide("UnThinkingChess-Updater/2.3").as_ptr(), 0, null_mut(), null_mut(), 0);
        if sess.is_null() { return Err("WinHttpOpen failed".into()); }
        WinHttpSetTimeouts(sess, 10000, 10000, 15000, 30000);
        let conn = WinHttpConnect(sess, wide(&host).as_ptr(), port, 0);
        if conn.is_null() {
            WinHttpCloseHandle(sess);
            return Err("WinHttpConnect failed".into());
        }
        let req = WinHttpOpenRequest(
            conn,
            wide("GET").as_ptr(),
            wide(&path).as_ptr(),
            null_mut(),
            null_mut(),
            null_mut(),
            WINHTTP_FLAG_SECURE,
        );
        if req.is_null() {
            WinHttpCloseHandle(conn);
            WinHttpCloseHandle(sess);
            return Err("WinHttpOpenRequest failed".into());
        }

        let mut hdrs = String::from("Accept: application/vnd.github+json\r\nUser-Agent: UnThinkingChess-Updater/2.3\r\nX-GitHub-Api-Version: 2022-11-28\r\n");
        if host != REPO_HOST { hdrs.clear(); }
        if let Some((start, end)) = range {
            hdrs.push_str(&format!("Range: bytes={start}-{end}\r\n"));
        }
        let hw = wide(&hdrs);
        let ok = WinHttpSendRequest(req, hw.as_ptr(), (hw.len() - 1) as u32, null_mut(), 0, 0, 0);
        if ok == 0 || WinHttpReceiveResponse(req, null_mut()) == 0 {
            WinHttpCloseHandle(req);
            WinHttpCloseHandle(conn);
            WinHttpCloseHandle(sess);
            return Err("network request failed".into());
        }

        let mut status: u32 = 0;
        let mut slen: u32 = 4;
        WinHttpQueryHeaders(
            req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null_mut(),
            &mut status as *mut _ as *mut c_void,
            &mut slen,
            null_mut(),
        );

        let mut out = Vec::new();
        let mut failed = false;
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(req, &mut avail) == 0 || avail as usize > 128 * 1024 * 1024 - out.len() {
                failed = true;
                break;
            }
            if avail == 0 { break; }
            let mut buf = vec![0u8; avail as usize];
            let mut got: u32 = 0;
            if WinHttpReadData(req, buf.as_mut_ptr() as *mut c_void, avail, &mut got) == 0 || got == 0 {
                failed = true;
                break;
            }
            out.extend_from_slice(&buf[..got as usize]);
        }

        WinHttpCloseHandle(req);
        WinHttpCloseHandle(conn);
        WinHttpCloseHandle(sess);
        if failed { return Err("Incomplete download".into()); }
        Ok((status, out))
    }
}

// Keep the exact version and digest the user was offered until they click Update.
#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    exe_url: String,
    blocks_url: String,
    digest: Option<[u8; 32]>,
}

#[derive(Clone, Debug)]
pub enum UpdateState {
    Idle,
    Checking,
    Available(Release),
    Installing,
}

impl UpdateState {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Idle => "Check Update",
            Self::Checking => "Checking…",
            Self::Available(_) => "Update",
            Self::Installing => "Updating…",
        }
    }

    pub fn busy(&self) -> bool {
        matches!(self, Self::Checking | Self::Installing)
    }
}

fn manifest(url: &str) -> Result<BlockManifest, String> {
    let (status, data) = http_get(url, None)?;
    if status != 200 { return Err(format!("Manifest HTTP {status}")); }
    parse_blocks_manifest(&String::from_utf8_lossy(&data)).ok_or("Invalid manifest".into())
}

fn release_from_json(json: &serde_json::Value, channel: UpdateChannel, local: &str)
    -> Result<Option<Release>, String>
{
    let tag = json["tag_name"].as_str().ok_or("Missing release tag")?;
    let nightly = channel == UpdateChannel::Nightly;
    if nightly {
        if tag != "nightly" { return Err("Invalid nightly tag".into()); }
    } else if version(tag)? <= version(local)? {
        return Ok(None);
    }
    let arch = if cfg!(target_arch = "x86") { "x86" } else { "x86_64" };
    let asset = |ext: &str| -> Result<_, String> {
        let name = format!("UnThinkingChess-windows-{arch}.{ext}");
        let item = json["assets"].as_array().and_then(|items|
            items.iter().find(|a| a["name"] == name)
        ).ok_or_else(|| format!("Missing .{ext} asset"))?;
        let url = format!("https://github.com/fadhlanel/UnThinkingChess/releases/download/{tag}/{name}");
        if item["browser_download_url"] != url { return Err("Invalid release URL".into()); }
        if item["state"] != "uploaded" || item["size"].as_u64().unwrap_or(0) == 0 {
            return Err("Release still uploading".into());
        }
        Ok((url, item))
    };
    let (exe_url, exe) = asset("exe")?;
    let (blocks_url, _) = asset("blocks")?;
    let digest = exe["digest"].as_str().map(|s|
        s.strip_prefix("sha256:").and_then(hex_decode).ok_or("Invalid release digest")
    ).transpose()?;
    let remote = if nightly {
        manifest(&blocks_url)?.version
    } else {
        tag.trim_start_matches('v').to_owned()
    };
    if version(&remote)? <= version(local)? { return Ok(None); }
    Ok(Some(Release { version: remote, exe_url, blocks_url, digest }))
}

pub fn check(channel: UpdateChannel) -> Result<Option<Release>, String> {
    let (status, body) = http_get(&format!("https://{REPO_HOST}{}", channel.path()), None)?;
    if status != 200 { return Err(format!("GitHub HTTP {status}")); }
    let json = serde_json::from_slice(&body).map_err(|_| "Invalid release response")?;
    release_from_json(&json, channel, CURRENT_VERSION)
}

pub fn install(release: &Release, capture_visible: bool) -> Result<(), String> {
    let manifest = manifest(&release.blocks_url)?;
    if manifest.version != release.version || version(&manifest.version)? <= version(CURRENT_VERSION)?
        || release.digest.is_some_and(|hash| hash != manifest.full_hash)
    {
        return Err("Release changed. Check again.".into());
    }
    let exe_path = std::env::current_exe().map_err(|_| "Cannot locate application")?;
    let local_bytes = std::fs::read(&exe_path).map_err(|_| "Cannot read application")?;
    let new_buf = assemble(&local_bytes, &manifest, |range| http_get(&release.exe_url, range))?;
    replace_exe(&exe_path, &new_buf)?;
    if let Err(error) = start_restarter(&exe_path, capture_visible) {
        std::fs::rename(backup_path(&exe_path), &exe_path)
            .map_err(|_| "Restart failed. Restore the .exe.old backup.")?;
        return Err(format!("Update rolled back. Could not start restarter: {error}"));
    }
    Ok(())
}

fn backup_path(exe: &Path) -> PathBuf {
    let mut path = exe.as_os_str().to_owned();
    path.push(".old");
    path.into()
}

// Run a short-lived copy of this build from the backup. A real process handle,
// inherited as stdin, stays valid even if we exit before the helper starts.
fn start_restarter(exe: &Path, capture_visible: bool) -> std::io::Result<()> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use std::process::Stdio;
    let handle = unsafe { crate::win::OpenProcess(0x00100000, 0, std::process::id()) }; // SYNCHRONIZE
    if handle.is_null() { return Err(std::io::Error::last_os_error()); }
    let parent = unsafe { OwnedHandle::from_raw_handle(handle) };
    let mut cmd = Command::new(backup_path(exe));
    cmd.arg("--restart-update").stdin(Stdio::from(parent));
    if capture_visible { cmd.arg("--capture-visible"); }
    cmd.spawn().map(|_| ())
}

pub fn restart_after_exit(capture_visible: bool) -> Result<(), String> {
    use std::os::windows::io::AsRawHandle;
    let backup = std::env::current_exe().map_err(|e| e.to_string())?;
    if backup.extension().is_none_or(|ext| ext != "old") {
        return Err("Invalid update backup".into());
    }
    let exe = backup.with_extension("");
    let parent = std::io::stdin().as_raw_handle();
    if unsafe { crate::win::WaitForSingleObject(parent, 30000) } != 0 {
        return Err("The previous app did not exit. Close it before reopening.".into());
    }
    let mut cmd = Command::new(&exe);
    cmd.stdin(std::process::Stdio::null());
    cmd.args(["--after-update", "0"]).args(extension_hashes());
    if capture_visible { cmd.arg("--capture-visible"); }
    // A scanner can briefly hold the freshly written file.
    for attempt in 0..=10 {
        match cmd.spawn() {
            Ok(_) => return Ok(()),
            Err(e) if attempt < 10 && matches!(e.raw_os_error(), Some(5 | 32 | 33)) =>
                std::thread::sleep(std::time::Duration::from_millis(200)),
            Err(e) => {
                std::fs::rename(&backup, &exe)
                    .map_err(|_| format!("Restart failed ({e}). Restore the .exe.old backup."))?;
                let mut previous = Command::new(&exe);
                if capture_visible { previous.arg("--capture-visible"); }
                previous.spawn().map_err(|_| "Update rolled back. Reopen the app.")?;
                return Err(format!("Update rolled back. The new version could not start: {e}"));
            }
        }
    }
    unreachable!()
}

fn assemble(local_bytes: &[u8], manifest: &BlockManifest,
    mut fetch: impl FnMut(Option<(usize, usize)>) -> Result<(u32, Vec<u8>), String>
) -> Result<Vec<u8>, String> {
    // Identify ONLY changed 4 KB blocks
    let bs = manifest.block_size;
    let mut new_buf = vec![0u8; manifest.total_size];
    let mut changed_ranges: Vec<(usize, usize)> = Vec::new();

    for (i, expected_hash) in manifest.blocks.iter().enumerate() {
        let start = i * bs;
        let end = ((i + 1) * bs).min(manifest.total_size);
        let unchanged = end <= local_bytes.len() && sha256(&local_bytes[start..end]) == *expected_hash;
        if unchanged {
            new_buf[start..end].copy_from_slice(&local_bytes[start..end]);
        } else {
            // Coalesce contiguous changed blocks into one Range request
            if let Some(last) = changed_ranges.last_mut() {
                if last.1 + 1 == start {
                    last.1 = end - 1;
                    continue;
                }
            }
            changed_ranges.push((start, end - 1));
        }
    }

    // One full download is cheaper than dozens of separate HTTPS connections.
    if changed_ranges.len() > 8 {
        let (status, bytes) = fetch(None)?;
        if status != 200 { return Err(format!("Download HTTP {status}")); }
        new_buf = bytes;
    } else {
        for (start, end) in changed_ranges {
            match fetch(Some((start, end)))? {
                (206, chunk) if chunk.len() == end - start + 1 => {
                    new_buf[start..=end].copy_from_slice(&chunk);
                }
                (200, bytes) => {
                    new_buf = bytes;
                    break;
                }
                (status, _) => return Err(format!("Download failed (HTTP {status})")),
            }
        }
    }
    if new_buf.len() != manifest.total_size || sha256(&new_buf) != manifest.full_hash {
        return Err("Update verification failed".into());
    }
    Ok(new_buf)
}

fn replace_exe(exe_path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let new_path = exe_path.with_extension(format!("exe.{}.new", std::process::id()));
    let old_path = backup_path(exe_path);
    let mut file = std::fs::File::create_new(&new_path).map_err(|_| "Cannot write to app folder")?;
    let result = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    let result = result.map_err(|_| "Cannot save update")
        .and_then(|_| std::fs::rename(exe_path, &old_path).map_err(|_| "Cannot replace running app"))
        .and_then(|_| {
            if std::fs::rename(&new_path, exe_path).is_err() {
                std::fs::rename(&old_path, exe_path).map_err(|_| "Restore the .exe.old backup")?;
                return Err("Update rolled back");
            }
            Ok(())
        });
    if result.is_err() { let _ = std::fs::remove_file(new_path); }
    result.map_err(String::from)
}

// The new EXE carries its own extensions. Only replace files which still match
// the previous build so a custom or unrelated extension is never overwritten.
const EXTENSIONS: [(&str, &[u8]); 6] = [
    ("ext/background.js", include_bytes!("../../ext/background.js")),
    ("ext/content.js", include_bytes!("../../ext/content.js")),
    ("ext/manifest.json", include_bytes!("../../ext/manifest.json")),
    ("ext-ff/background.js", include_bytes!("../../ext-ff/background.js")),
    ("ext-ff/content.js", include_bytes!("../../ext-ff/content.js")),
    ("ext-ff/manifest.json", include_bytes!("../../ext-ff/manifest.json")),
];

pub fn extension_hashes() -> Vec<String> {
    EXTENSIONS.iter().map(|(_, bytes)| hex_encode(&sha256(bytes))).collect()
}

pub fn refresh_extensions(root: &Path, previous: &[String]) -> std::io::Result<bool> {
    use std::fs;
    use std::io::{Error, Write};
    let mut changes = Vec::new();
    for (i, (name, contents)) in EXTENSIONS.iter().enumerate() {
        let file = root.join(name);
        let dir = file.parent().unwrap();
        if !dir.try_exists()? { continue; }
        if dir.is_symlink() || file.is_symlink() {
            return Err(Error::other("Linked extension"));
        }
        let current = fs::read(&file)?;
        if current == *contents { continue; }
        if previous.get(i) != Some(&hex_encode(&sha256(&current))) {
            return Err(Error::other("Modified extension"));
        }
        changes.push((file, contents));
    }
    for (file, data) in &changes {
        let temp = file.with_extension(format!("{}.new", std::process::id()));
        let mut output = fs::File::create_new(&temp)?;
        let write = output.write_all(data).and_then(|_| output.sync_all());
        drop(output);
        if let Err(error) = write.and_then(|_| fs::rename(&temp, file)) {
            let _ = fs::remove_file(temp);
            return Err(error);
        }
    }
    Ok(!changes.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_only_offers_complete_newer_windows_releases() {
        let channel = UpdateChannel::Releases;
        let arch = if cfg!(target_arch = "x86") { "x86" } else { "x86_64" };
        let assets = ["exe", "blocks"].map(|ext| {
            let name = format!("UnThinkingChess-windows-{arch}.{ext}");
            serde_json::json!({
                "name": name,
                "state": "uploaded",
                "size": 100,
                "browser_download_url": format!("https://github.com/fadhlanel/UnThinkingChess/releases/download/v2.10.0/{name}")
            })
        });
        let mut json = serde_json::json!({"tag_name": "v2.10.0", "assets": assets});
        assert_eq!(UpdateState::Idle.label(), "Check Update");
        for local in ["2.10.0", "3.0.0"] {
            assert!(release_from_json(&json, channel, local).unwrap().is_none());
        }
        let release = release_from_json(&json, channel, "2.9.9").unwrap().unwrap();
        assert_eq!(release.version, "2.10.0");
        assert_eq!(UpdateState::Available(release).label(), "Update");
        json["assets"][0]["state"] = "starter".into();
        assert!(release_from_json(&json, channel, "2.9.9").is_err());
        json["assets"][0]["state"] = "uploaded".into();
        json["assets"][0]["browser_download_url"] = "https://example.org/file".into();
        assert!(release_from_json(&json, channel, "2.9.9").is_err());
        json["assets"] = serde_json::json!([]);
        assert!(release_from_json(&json, channel, "2.9.9").is_err());
        json["tag_name"] = "v3.0.0-beta".into();
        assert!(release_from_json(&json, channel, "2.9.9").is_err());
    }

    #[test]
    fn patch_accepts_ranges_or_full_exe_and_rejects_corruption() {
        let old = vec![1; BLOCK_SIZE + 15];
        let mut new = old.clone();
        new[BLOCK_SIZE] = 2;
        let manifest = BlockManifest {
            version: "3.0.0".into(),
            total_size: new.len(),
            block_size: BLOCK_SIZE,
            full_hash: sha256(&new),
            blocks: new.chunks(BLOCK_SIZE).map(sha256).collect(),
        };
        let result = assemble(&old, &manifest, |range| {
            assert_eq!(range, Some((BLOCK_SIZE, new.len() - 1)));
            Ok((206, new[BLOCK_SIZE..].to_vec()))
        });
        assert_eq!(result.unwrap(), new);
        assert_eq!(assemble(&old, &manifest, |_| Ok((200, new.clone()))).unwrap(), new);
        assert!(assemble(&old, &manifest, |_| Ok((200, vec![0; 15]))).is_err());
        assert!(assemble(&old, &manifest, |_| Ok((206, vec![0; 15]))).is_err());
    }

    #[test]
    fn executable_swap_keeps_previous_build() {
        let root = std::env::temp_dir().join(format!("utc-swap-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let exe = root.join("app.exe");
        std::fs::write(&exe, b"old").unwrap();
        replace_exe(&exe, b"new").unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        assert_eq!(std::fs::read(exe.with_extension("exe.old")).unwrap(), b"old");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn extension_reload_only_when_bundled_files_change() {
        let root = std::env::temp_dir().join(format!("utc-ext-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let mut hashes = extension_hashes();
        assert!(!refresh_extensions(&root, &hashes).unwrap());
        std::fs::create_dir(root.join("ext")).unwrap();
        for (name, bytes) in &EXTENSIONS[..3] {
            std::fs::write(root.join(name), bytes).unwrap();
        }
        assert!(!refresh_extensions(&root, &hashes).unwrap());
        let path = root.join(EXTENSIONS[0].0);
        std::fs::write(&path, b"old").unwrap();
        assert!(refresh_extensions(&root, &hashes).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"old");
        hashes[0] = hex_encode(&sha256(b"old"));
        assert!(refresh_extensions(&root, &hashes).unwrap());
        assert_eq!(std::fs::read(path).unwrap(), EXTENSIONS[0].1);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn sha256_known_vector() {
        assert_eq!(
            hex_encode(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn blocks_manifest_roundtrip() {
        let tmp = std::env::temp_dir().join("unchess_blk_test.bin");
        std::fs::write(&tmp, vec![42u8; 10_000]).unwrap();
        let text = generate_blocks_manifest(&tmp, "2.1.0").unwrap();
        let _ = std::fs::remove_file(&tmp);
        let parsed = parse_blocks_manifest(&text).unwrap();
        assert_eq!(parsed.version, "2.1.0");
        assert_eq!(parsed.total_size, 10_000);
        assert_eq!(parsed.blocks.len(), 3);
    }
}
