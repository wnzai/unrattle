//! Pure-Rust, zero-dependency ZIP (including ZIP64) and RFC 1951 DEFLATE reader.
//! Enforces path-traversal (zip slip), symlink, encryption, entry-count, and
//! uncompressed-size bounds before returning any file contents.

use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom};

pub struct Limits {
    pub max_entries: usize,
    pub max_file_bytes: u64,
    pub max_total_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_entries: 100_000,
            max_file_bytes: 8 * 1024 * 1024,
            max_total_bytes: 128 * 1024 * 1024,
        }
    }
}

pub const MAX_PATH_DEPTH: usize = 32;

/// Upper bound on the DEFLATE expansion ratio (RFC 1951 caps it near 1032:1).
const MAX_DEFLATE_RATIO: u64 = 1_032;

#[derive(Debug, Clone)]
pub struct ZipEntry {
    pub name: String,
    raw_name: Vec<u8>,
    pub is_dir: bool,
    pub is_symlink: bool,
    method: u16,
    crc32: u32,
    compressed_size: u64,
    pub uncompressed_size: u64,
    local_header_offset: u64,
}

pub struct ZipArchive<R> {
    reader: R,
    cd_offset: u64,
    entries: Vec<ZipEntry>,
    limits: Limits,
    extracted_total: u64,
}

impl<R: Read + Seek> ZipArchive<R> {
    pub fn open(mut reader: R, limits: Limits) -> Result<Self, String> {
        let file_len = reader
            .seek(SeekFrom::End(0))
            .map_err(|e| format!("cannot seek ZIP archive: {e}"))?;
        if file_len < 22 {
            return Err("invalid or truncated ZIP archive".into());
        }

        // Locate End of Central Directory (EOCD) record within the last 65,557 bytes.
        let tail_len = file_len.min(65_535 + 22) as usize;
        let tail_start = file_len - tail_len as u64;
        reader
            .seek(SeekFrom::Start(tail_start))
            .map_err(|e| format!("cannot read ZIP tail: {e}"))?;
        let mut tail = vec![0u8; tail_len];
        reader
            .read_exact(&mut tail)
            .map_err(|e| format!("cannot read ZIP tail: {e}"))?;

        let mut eocd_rel = None;
        for pos in (0..=tail_len - 22).rev() {
            if u32_le(&tail[pos..]) == 0x0605_4b50 {
                let comment_len = u16_le(&tail[pos + 20..]) as usize;
                if pos + 22 + comment_len == tail_len {
                    eocd_rel = Some(pos);
                    break;
                }
            }
        }
        let eocd_rel = eocd_rel.ok_or_else(|| "invalid ZIP archive (missing EOCD)".to_string())?;
        let eocd_pos = tail_start + eocd_rel as u64;
        let eocd = &tail[eocd_rel..];

        let disk_no = u16_le(&eocd[4..]);
        let cd_disk = u16_le(&eocd[6..]);
        let entries_disk = u16_le(&eocd[8..]);
        let entries_total = u16_le(&eocd[10..]);
        let cd_size_32 = u32_le(&eocd[12..]);
        let cd_offset_32 = u32_le(&eocd[16..]);

        let needs_zip64 = disk_no == 0xFFFF
            || cd_disk == 0xFFFF
            || entries_disk == 0xFFFF
            || entries_total == 0xFFFF
            || cd_size_32 == 0xFFFF_FFFF
            || cd_offset_32 == 0xFFFF_FFFF;

        let (entry_count, cd_size, cd_offset) =
            if needs_zip64 || has_zip64_locator(&mut reader, eocd_pos)? {
                parse_zip64_eocd(&mut reader, eocd_pos)?
            } else {
                if disk_no != 0 || cd_disk != 0 || entries_disk != entries_total {
                    return Err("multi-disk ZIP archives are unsupported".into());
                }
                (entries_total as u64, cd_size_32 as u64, cd_offset_32 as u64)
            };

        if entry_count > limits.max_entries as u64 {
            return Err(format!(
                "ZIP archive exceeds entry limit ({} > {})",
                entry_count, limits.max_entries
            ));
        }
        let entry_count_usize = usize::try_from(entry_count)
            .map_err(|_| format!("ZIP archive exceeds entry limit ({entry_count})"))?;
        if cd_offset
            .checked_add(cd_size)
            .is_none_or(|end| end > file_len)
        {
            return Err("invalid ZIP central directory bounds".into());
        }
        // Central directory itself should not be absurdly large.
        if cd_size > 128 * 1024 * 1024 {
            return Err("ZIP central directory exceeds size limit".into());
        }
        // Each central directory entry header is at least 46 bytes; reject forged
        // entry counts before pre-allocating buffers.
        if entry_count
            .checked_mul(46)
            .is_none_or(|min_cd| min_cd > cd_size)
        {
            return Err("corrupt ZIP central directory entry count".into());
        }
        let cd_size_usize = usize::try_from(cd_size)
            .map_err(|_| "ZIP central directory exceeds size limit".to_string())?;

        reader
            .seek(SeekFrom::Start(cd_offset))
            .map_err(|e| format!("cannot seek ZIP central directory: {e}"))?;
        let mut cd = vec![0u8; cd_size_usize];
        reader
            .read_exact(&mut cd)
            .map_err(|e| format!("cannot read ZIP central directory: {e}"))?;

        let mut entries = Vec::with_capacity(entry_count_usize);
        let mut seen = HashSet::with_capacity(entry_count_usize);
        let mut pos = 0usize;
        for _ in 0..entry_count_usize {
            if pos + 46 > cd.len() || u32_le(&cd[pos..]) != 0x0201_4b50 {
                return Err("corrupt ZIP central directory entry".into());
            }
            let flags = u16_le(&cd[pos + 8..]);
            if flags & 1 != 0 {
                return Err("encrypted ZIP entries are unsupported".into());
            }
            let method = u16_le(&cd[pos + 10..]);
            let crc32 = u32_le(&cd[pos + 16..]);
            let mut compressed_size = u32_le(&cd[pos + 20..]) as u64;
            let mut uncompressed_size = u32_le(&cd[pos + 24..]) as u64;
            let name_len = u16_le(&cd[pos + 28..]) as usize;
            let extra_len = u16_le(&cd[pos + 30..]) as usize;
            let comment_len = u16_le(&cd[pos + 32..]) as usize;
            let external_attr = u32_le(&cd[pos + 38..]);
            let mut local_header_offset = u32_le(&cd[pos + 42..]) as u64;

            let header_end = pos
                .checked_add(46)
                .and_then(|v| v.checked_add(name_len))
                .and_then(|v| v.checked_add(extra_len))
                .and_then(|v| v.checked_add(comment_len))
                .ok_or_else(|| "corrupt ZIP entry lengths".to_string())?;
            if header_end > cd.len() {
                return Err("truncated ZIP central directory entry".into());
            }

            let is_symlink = ((external_attr >> 16) & 0o170000) == 0o120000;

            let raw_name = &cd[pos + 46..pos + 46 + name_len];
            let raw_str = std::str::from_utf8(raw_name)
                .map_err(|_| "ZIP entry path is not valid UTF-8".to_string())?;
            let name = normalize_entry_path(raw_str)?;

            // Parse ZIP64 extended information extra field (0x0001) when needed.
            let extra = &cd[pos + 46 + name_len..pos + 46 + name_len + extra_len];
            apply_zip64_extra(
                extra,
                &mut uncompressed_size,
                &mut compressed_size,
                &mut local_header_offset,
            )?;

            let is_dir = name.ends_with('/');
            let key = name.trim_end_matches('/').to_owned();
            if !seen.insert(key) {
                return Err(format!("ZIP archive contains duplicate path '{name}'"));
            }

            entries.push(ZipEntry {
                name,
                raw_name: raw_name.to_vec(),
                is_dir,
                is_symlink,
                method,
                crc32,
                compressed_size,
                uncompressed_size,
                local_header_offset,
            });
            pos = header_end;
        }
        if pos != cd.len() {
            return Err("trailing data in ZIP central directory".into());
        }

        Ok(Self {
            reader,
            cd_offset,
            entries,
            limits,
            extracted_total: 0,
        })
    }

    pub fn entries(&self) -> &[ZipEntry] {
        &self.entries
    }

    pub fn read_entry(&mut self, index: usize) -> Result<Vec<u8>, String> {
        let entry = self
            .entries
            .get(index)
            .ok_or_else(|| "ZIP entry index out of bounds".to_string())?
            .clone();
        if entry.is_dir {
            return Ok(Vec::new());
        }
        if entry.is_symlink {
            return Err(format!(
                "refusing to extract symbolic link '{}'",
                entry.name
            ));
        }
        self.read_entry_raw(&entry, true)
    }

    /// Reads the UTF-8 link target path of a symbolic link entry (max 512 bytes)
    /// without extracting anything to the filesystem.
    pub fn read_symlink_target(&mut self, index: usize) -> Result<String, String> {
        let entry = self
            .entries
            .get(index)
            .ok_or_else(|| "ZIP entry index out of bounds".to_string())?
            .clone();
        if !entry.is_symlink || entry.uncompressed_size > 512 {
            return Err("invalid ZIP symbolic link entry".into());
        }
        let bytes = self.read_entry_raw(&entry, false)?;
        String::from_utf8(bytes).map_err(|_| "ZIP symlink target is not valid UTF-8".to_owned())
    }

    fn read_entry_raw(&mut self, entry: &ZipEntry, count_budget: bool) -> Result<Vec<u8>, String> {
        if entry.method != 0 && entry.method != 8 {
            return Err(format!(
                "unsupported ZIP compression method {} for '{}'",
                entry.method, entry.name
            ));
        }
        if entry.uncompressed_size > self.limits.max_file_bytes {
            return Err(format!(
                "ZIP entry '{}' exceeds file size limit ({} > {} bytes)",
                entry.name, entry.uncompressed_size, self.limits.max_file_bytes
            ));
        }
        let next_total = self
            .extracted_total
            .checked_add(entry.uncompressed_size)
            .ok_or_else(|| "ZIP total extracted size overflow".to_string())?;
        if next_total > self.limits.max_total_bytes {
            return Err(format!(
                "ZIP extracted size exceeds limit ({} bytes)",
                self.limits.max_total_bytes
            ));
        }

        // Read and verify Local File Header.
        self.reader
            .seek(SeekFrom::Start(entry.local_header_offset))
            .map_err(|e| format!("cannot seek ZIP local header: {e}"))?;
        let mut lfh = [0u8; 30];
        self.reader
            .read_exact(&mut lfh)
            .map_err(|e| format!("cannot read ZIP local header: {e}"))?;
        if u32_le(&lfh[0..]) != 0x0403_4b50 {
            return Err(format!("invalid ZIP local header for '{}'", entry.name));
        }
        if u16_le(&lfh[6..]) & 1 != 0 {
            return Err("encrypted ZIP entry".into());
        }
        if u16_le(&lfh[8..]) != entry.method {
            return Err(format!("ZIP compression mismatch for '{}'", entry.name));
        }
        let lfh_name_len = u16_le(&lfh[26..]) as usize;
        let lfh_extra_len = u16_le(&lfh[28..]) as usize;
        let mut lfh_name = vec![0u8; lfh_name_len];
        self.reader
            .read_exact(&mut lfh_name)
            .map_err(|e| format!("cannot read ZIP local filename: {e}"))?;
        if lfh_name != entry.raw_name.as_slice() {
            return Err(format!("ZIP local filename mismatch for '{}'", entry.name));
        }

        let data_start = entry
            .local_header_offset
            .checked_add(30)
            .and_then(|v| v.checked_add(lfh_name_len as u64))
            .and_then(|v| v.checked_add(lfh_extra_len as u64))
            .ok_or_else(|| "ZIP data offset overflow".to_string())?;
        let data_end = data_start
            .checked_add(entry.compressed_size)
            .ok_or_else(|| "ZIP data end overflow".to_string())?;
        if data_end > self.cd_offset {
            return Err(format!(
                "ZIP entry '{}' overlaps central directory",
                entry.name
            ));
        }
        if entry.compressed_size
            > self
                .limits
                .max_file_bytes
                .saturating_mul(2)
                .max(16 * 1024 * 1024)
        {
            return Err(format!(
                "ZIP entry '{}' compressed payload too large",
                entry.name
            ));
        }
        // DEFLATE cannot expand by more than ~1032:1 (a 258-byte match costs at
        // least 2 bits), so a larger declared ratio is a forged header. Rejecting
        // it before allocation bounds the output buffer by the compressed bytes
        // actually present; `inflate_raw` then enforces the declared size as a
        // hard streaming cap on the real decompressed output.
        if entry.method == 8
            && entry.uncompressed_size
                > entry
                    .compressed_size
                    .saturating_mul(MAX_DEFLATE_RATIO)
                    .saturating_add(1024)
        {
            return Err(format!(
                "ZIP entry '{}' declares an impossible expansion ratio (possible ZIP bomb)",
                entry.name
            ));
        }

        let compressed_size_usize = usize::try_from(entry.compressed_size)
            .map_err(|_| format!("ZIP entry '{}' compressed payload too large", entry.name))?;
        let uncompressed_size_usize = usize::try_from(entry.uncompressed_size).map_err(|_| {
            format!(
                "ZIP entry '{}' exceeds file size limit ({} > {} bytes)",
                entry.name, entry.uncompressed_size, self.limits.max_file_bytes
            )
        })?;

        self.reader
            .seek(SeekFrom::Start(data_start))
            .map_err(|e| format!("cannot seek ZIP payload: {e}"))?;
        let mut compressed = vec![0u8; compressed_size_usize];
        self.reader
            .read_exact(&mut compressed)
            .map_err(|e| format!("cannot read ZIP payload: {e}"))?;

        let out = if entry.method == 0 {
            if compressed.len() as u64 != entry.uncompressed_size {
                return Err(format!("stored ZIP size mismatch for '{}'", entry.name));
            }
            compressed
        } else {
            inflate_raw(&compressed, uncompressed_size_usize)
                .map_err(|e| format!("cannot inflate '{}': {e}", entry.name))?
        };

        if out.len() as u64 != entry.uncompressed_size {
            return Err(format!(
                "ZIP decompressed size mismatch for '{}'",
                entry.name
            ));
        }
        if crc32(&out) != entry.crc32 {
            return Err(format!("ZIP CRC-32 mismatch for '{}'", entry.name));
        }
        if count_budget {
            self.extracted_total = next_total;
        }
        Ok(out)
    }
}

fn has_zip64_locator<R: Read + Seek>(reader: &mut R, eocd_pos: u64) -> Result<bool, String> {
    if eocd_pos < 20 {
        return Ok(false);
    }
    reader
        .seek(SeekFrom::Start(eocd_pos - 20))
        .map_err(|e| format!("cannot seek ZIP64 locator: {e}"))?;
    let mut loc = [0u8; 4];
    reader
        .read_exact(&mut loc)
        .map_err(|e| format!("cannot read ZIP64 locator: {e}"))?;
    Ok(u32_le(&loc) == 0x0706_4b50)
}

fn parse_zip64_eocd<R: Read + Seek>(
    reader: &mut R,
    eocd_pos: u64,
) -> Result<(u64, u64, u64), String> {
    if eocd_pos < 20 {
        return Err("invalid ZIP64 archive (missing locator)".into());
    }
    reader
        .seek(SeekFrom::Start(eocd_pos - 20))
        .map_err(|e| format!("cannot seek ZIP64 locator: {e}"))?;
    let mut loc = [0u8; 20];
    reader
        .read_exact(&mut loc)
        .map_err(|e| format!("cannot read ZIP64 locator: {e}"))?;
    if u32_le(&loc[0..]) != 0x0706_4b50 {
        return Err("invalid ZIP64 EOCD locator".into());
    }
    let disk_start = u32_le(&loc[4..]);
    let zip64_offset = u64_le(&loc[8..]);
    let total_disks = u32_le(&loc[16..]);
    if disk_start != 0 || total_disks > 1 {
        return Err("multi-disk ZIP64 archives are unsupported".into());
    }

    reader
        .seek(SeekFrom::Start(zip64_offset))
        .map_err(|e| format!("cannot seek ZIP64 EOCD: {e}"))?;
    let mut rec = [0u8; 56];
    reader
        .read_exact(&mut rec)
        .map_err(|e| format!("cannot read ZIP64 EOCD: {e}"))?;
    if u32_le(&rec[0..]) != 0x0606_4b50 {
        return Err("invalid ZIP64 EOCD signature".into());
    }
    let disk_no = u32_le(&rec[16..]);
    let cd_disk = u32_le(&rec[20..]);
    let entries_disk = u64_le(&rec[24..]);
    let entries_total = u64_le(&rec[32..]);
    let cd_size = u64_le(&rec[40..]);
    let cd_offset = u64_le(&rec[48..]);
    if disk_no != 0 || cd_disk != 0 || entries_disk != entries_total {
        return Err("multi-disk ZIP64 archives are unsupported".into());
    }
    Ok((entries_total, cd_size, cd_offset))
}

fn apply_zip64_extra(
    extra: &[u8],
    uncompressed: &mut u64,
    compressed: &mut u64,
    offset: &mut u64,
) -> Result<(), String> {
    let need_uncomp = *uncompressed == 0xFFFF_FFFF;
    let need_comp = *compressed == 0xFFFF_FFFF;
    let need_off = *offset == 0xFFFF_FFFF;
    if !need_uncomp && !need_comp && !need_off {
        return Ok(());
    }
    let mut i = 0;
    while i + 4 <= extra.len() {
        let id = u16_le(&extra[i..]);
        let size = u16_le(&extra[i + 2..]) as usize;
        i += 4;
        if i + size > extra.len() {
            return Err("corrupt ZIP extra field".into());
        }
        if id == 0x0001 {
            let mut p = i;
            if need_uncomp {
                if p + 8 > i + size {
                    return Err("truncated ZIP64 uncompressed size".into());
                }
                *uncompressed = u64_le(&extra[p..]);
                p += 8;
            }
            if need_comp {
                if p + 8 > i + size {
                    return Err("truncated ZIP64 compressed size".into());
                }
                *compressed = u64_le(&extra[p..]);
                p += 8;
            }
            if need_off {
                if p + 8 > i + size {
                    return Err("truncated ZIP64 offset".into());
                }
                *offset = u64_le(&extra[p..]);
            }
            return Ok(());
        }
        i += size;
    }
    Err("missing ZIP64 extra field for oversized entry".into())
}

/// Normalizes Windows backslash (`\`) path separators to `/` and rejects unsafe
/// ZIP entry paths (path traversal, absolute/UNC paths, drive letters, control
/// characters, empty segments, and excessive nesting depth).
pub fn normalize_entry_path(raw: &str) -> Result<String, String> {
    if raw.is_empty() || raw.len() > 513 {
        return Err(format!("unsafe ZIP entry path length: '{raw}'"));
    }
    if raw.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(format!("control character in ZIP entry path: '{raw}'"));
    }
    let mut decoded = raw.to_owned();
    for _ in 0..4 {
        if !decoded.contains('%') {
            break;
        }
        decoded = percent_decode_once(&decoded)
            .ok_or_else(|| format!("unsafe percent-encoded ZIP entry path: '{raw}'"))?;
    }
    if decoded.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(format!("control character in ZIP entry path: '{raw}'"));
    }
    if decoded.contains(':') {
        return Err(format!("unsafe ZIP entry path (drive or colon): '{raw}'"));
    }
    let normalized = decoded.replace('\\', "/");
    if normalized.starts_with('/') {
        return Err(format!("unsafe absolute ZIP entry path: '{raw}'"));
    }
    let trimmed = normalized.strip_suffix('/').unwrap_or(&normalized);
    if trimmed.is_empty() || trimmed.ends_with('/') {
        return Err(format!("unsafe ZIP entry path: '{raw}'"));
    }
    let mut depth = 0usize;
    for part in trimmed.split('/') {
        if matches!(part, "" | "." | "..") {
            return Err(format!("path traversal in ZIP entry: '{raw}'"));
        }
        if part.ends_with(['.', ' ']) || part.contains(['|', '?', '*', '<', '>', '"']) {
            return Err(format!("unsafe ZIP entry path component: '{raw}'"));
        }
        let stem = part.split('.').next().unwrap_or(part);
        if matches!(
            stem.to_ascii_lowercase().as_str(),
            "con" | "prn" | "aux" | "nul"
        ) || (stem.is_ascii()
            && stem.len() == 4
            && matches!(stem[..3].to_ascii_lowercase().as_str(), "com" | "lpt")
            && matches!(stem.as_bytes()[3], b'1'..=b'9'))
        {
            return Err(format!("reserved ZIP entry path component: '{raw}'"));
        }
        depth += 1;
        if depth > MAX_PATH_DEPTH {
            return Err(format!(
                "ZIP entry path exceeds max nesting depth ({MAX_PATH_DEPTH}): '{raw}'"
            ));
        }
    }
    Ok(normalized)
}

fn percent_decode_once(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let hex = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    };
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex(bytes[i + 1])?;
            let lo = hex(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn u16_le(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}

fn u32_le(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

fn u64_le(b: &[u8]) -> u64 {
    u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

/// Slicing-by-8 CRC-32 tables (IEEE 802.3), built at compile time.
const CRC32_TABLES: [[u32; 256]; 8] = {
    let mut tables = [[0u32; 256]; 8];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
            bit += 1;
        }
        tables[0][i] = crc;
        i += 1;
    }
    let mut t = 1;
    while t < 8 {
        let mut i = 0;
        while i < 256 {
            let prev = tables[t - 1][i];
            tables[t][i] = (prev >> 8) ^ tables[0][(prev & 0xFF) as usize];
            i += 1;
        }
        t += 1;
    }
    tables
};

pub fn crc32(data: &[u8]) -> u32 {
    let t = &CRC32_TABLES;
    let mut crc = 0xFFFF_FFFFu32;
    let split = data.len() - data.len() % 8;
    let (body, tail) = data.split_at(split);
    let mut i = 0;
    while i < body.len() {
        let c = &body[i..i + 8];
        let lo = crc ^ u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
        crc = t[7][(lo & 0xFF) as usize]
            ^ t[6][((lo >> 8) & 0xFF) as usize]
            ^ t[5][((lo >> 16) & 0xFF) as usize]
            ^ t[4][(lo >> 24) as usize]
            ^ t[3][c[4] as usize]
            ^ t[2][c[5] as usize]
            ^ t[1][c[6] as usize]
            ^ t[0][c[7] as usize];
        i += 8;
    }
    for &byte in tail {
        crc = (crc >> 8) ^ t[0][((crc ^ byte as u32) & 0xFF) as usize];
    }
    !crc
}

// ---------- RFC 1951 raw DEFLATE decompressor ----------

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u64,
    bits: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            buf: 0,
            bits: 0,
        }
    }

    #[inline]
    fn fill(&mut self, needed: u32) -> Result<(), &'static str> {
        while self.bits < needed {
            if self.pos >= self.data.len() {
                return Err("unexpected end of deflate stream");
            }
            self.buf |= (self.data[self.pos] as u64) << self.bits;
            self.pos += 1;
            self.bits += 8;
        }
        Ok(())
    }

    #[inline]
    fn read_bits(&mut self, n: u32) -> Result<u32, &'static str> {
        if n == 0 {
            return Ok(0);
        }
        self.fill(n)?;
        let val = (self.buf & ((1u64 << n) - 1)) as u32;
        self.buf >>= n;
        self.bits -= n;
        Ok(val)
    }

    /// Returns the next `n` bits without consuming them, plus how many of
    /// those bits really exist (the rest read as zero at end of input).
    #[inline]
    fn peek(&mut self, n: u32) -> (u32, u32) {
        // Top up to at least 56 buffered bits so the following length/distance
        // reads rarely need to touch the input slice again.
        while self.bits <= 56 && self.pos < self.data.len() {
            self.buf |= (self.data[self.pos] as u64) << self.bits;
            self.pos += 1;
            self.bits += 8;
        }
        ((self.buf & ((1u64 << n) - 1)) as u32, self.bits.min(n))
    }

    #[inline]
    fn consume(&mut self, n: u32) {
        debug_assert!(n <= self.bits);
        self.buf >>= n;
        self.bits -= n;
    }

    fn align_byte(&mut self) {
        let drop = self.bits & 7;
        self.buf >>= drop;
        self.bits -= drop;
    }

    fn read_u16_aligned(&mut self) -> Result<u16, &'static str> {
        let lo = self.read_bits(8)? as u16;
        let hi = self.read_bits(8)? as u16;
        Ok(lo | (hi << 8))
    }

    fn read_bytes_aligned(&mut self, len: usize, out: &mut Vec<u8>) -> Result<(), &'static str> {
        let mut remaining = len;
        while remaining > 0 && self.bits >= 8 {
            out.push((self.buf & 0xFF) as u8);
            self.buf >>= 8;
            self.bits -= 8;
            remaining -= 1;
        }
        if self.pos + remaining > self.data.len() {
            return Err("unexpected end of stored deflate block");
        }
        out.extend_from_slice(&self.data[self.pos..self.pos + remaining]);
        self.pos += remaining;
        Ok(())
    }
}

/// Number of low-order stream bits resolved by one `Huffman::fast` lookup.
const FAST_BITS: u32 = 9;

struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
    /// Indexed by the next `FAST_BITS` stream bits (LSB-first). Each slot is
    /// `(symbol << 4) | code_len` for codes no longer than `FAST_BITS`, or 0
    /// when the code is longer (or the prefix is unused) and the canonical
    /// bit-by-bit decoder must resolve it.
    fast: Vec<u16>,
}

impl Huffman {
    fn from_lengths(lengths: &[u8]) -> Result<Self, &'static str> {
        let mut counts = [0u16; 16];
        for &len in lengths {
            if len > 15 {
                return Err("invalid Huffman code length");
            }
            if len > 0 {
                counts[len as usize] += 1;
            }
        }
        let mut offsets = [0u16; 16];
        let mut total = 0u16;
        for bits in 1..=15 {
            offsets[bits] = total;
            total = total
                .checked_add(counts[bits])
                .ok_or("Huffman symbol count overflow")?;
        }
        let mut symbols = vec![0u16; total as usize];
        for (sym, &len) in lengths.iter().enumerate() {
            if len > 0 {
                let idx = offsets[len as usize] as usize;
                symbols[idx] = sym as u16;
                offsets[len as usize] += 1;
            }
        }

        // Canonical codes in symbol order (RFC 1951 section 3.2.2). Only
        // complete, non-oversubscribed prefixes are cached; anything else is
        // left to the slow path, which reports invalid codes exactly as before.
        let mut fast = vec![0u16; 1 << FAST_BITS];
        let mut next_code = [0u32; 16];
        let mut code = 0u32;
        let mut oversubscribed = false;
        for bits in 1..=15 {
            code = (code + counts[bits - 1] as u32) << 1;
            next_code[bits] = code;
            if code + counts[bits] as u32 > (1u32 << bits) {
                oversubscribed = true;
            }
        }
        if !oversubscribed {
            for (sym, &len) in lengths.iter().enumerate() {
                let len = len as u32;
                if len == 0 || len > FAST_BITS {
                    continue;
                }
                let code = next_code[len as usize];
                next_code[len as usize] += 1;
                // Stream bits arrive LSB-first, so index by the bit-reversed code.
                let rev = code.reverse_bits() >> (32 - len);
                let entry = ((sym as u16) << 4) | len as u16;
                let mut idx = rev as usize;
                while idx < fast.len() {
                    fast[idx] = entry;
                    idx += 1 << len;
                }
            }
        }
        Ok(Self {
            counts,
            symbols,
            fast,
        })
    }

    #[inline]
    fn decode(&self, reader: &mut BitReader<'_>) -> Result<u16, &'static str> {
        // `peek` never fails: near the end of the stream missing bits read as
        // zero, and a hit is only taken when the code fits in the real bits.
        let (window, available) = reader.peek(FAST_BITS);
        let entry = self.fast[window as usize];
        let len = (entry & 0xF) as u32;
        if entry != 0 && len <= available {
            reader.consume(len);
            return Ok(entry >> 4);
        }
        self.decode_slow(reader)
    }

    fn decode_slow(&self, reader: &mut BitReader<'_>) -> Result<u16, &'static str> {
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: i32 = 0;
        for len in 1..=15 {
            code |= reader.read_bits(1)? as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                return Ok(self.symbols[(index + (code - first)) as usize]);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("invalid Huffman code in deflate stream")
    }
}

fn fixed_tables() -> (Huffman, Huffman) {
    let mut lit_lens = [0u8; 288];
    lit_lens[0..=143].fill(8);
    lit_lens[144..=255].fill(9);
    lit_lens[256..=279].fill(7);
    lit_lens[280..=287].fill(8);
    let dist_lens = [5u8; 32];
    (
        Huffman::from_lengths(&lit_lens).unwrap(),
        Huffman::from_lengths(&dist_lens).unwrap(),
    )
}

fn dynamic_tables(reader: &mut BitReader<'_>) -> Result<(Huffman, Huffman), &'static str> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let hlit = reader.read_bits(5)? as usize + 257;
    let hdist = reader.read_bits(5)? as usize + 1;
    let hclen = reader.read_bits(4)? as usize + 4;
    if hlit > 286 || hdist > 30 {
        return Err("invalid dynamic Huffman header");
    }
    let mut code_lens = [0u8; 19];
    for &idx in ORDER.iter().take(hclen) {
        code_lens[idx] = reader.read_bits(3)? as u8;
    }
    let code_tree = Huffman::from_lengths(&code_lens)?;
    let total = hlit + hdist;
    let mut lengths = Vec::with_capacity(total);
    while lengths.len() < total {
        let sym = code_tree.decode(reader)?;
        match sym {
            0..=15 => lengths.push(sym as u8),
            16 => {
                let prev = *lengths
                    .last()
                    .ok_or("repeat code with no previous length")?;
                let repeat = reader.read_bits(2)? as usize + 3;
                if lengths.len() + repeat > total {
                    return Err("Huffman code length table overflow");
                }
                lengths.resize(lengths.len() + repeat, prev);
            }
            17 => {
                let repeat = reader.read_bits(3)? as usize + 3;
                if lengths.len() + repeat > total {
                    return Err("Huffman code length table overflow");
                }
                lengths.resize(lengths.len() + repeat, 0);
            }
            18 => {
                let repeat = reader.read_bits(7)? as usize + 11;
                if lengths.len() + repeat > total {
                    return Err("Huffman code length table overflow");
                }
                lengths.resize(lengths.len() + repeat, 0);
            }
            _ => return Err("invalid code length symbol"),
        }
    }
    let lit = Huffman::from_lengths(&lengths[..hlit])?;
    let dist = Huffman::from_lengths(&lengths[hlit..])?;
    Ok((lit, dist))
}

const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

pub fn inflate_raw(input: &[u8], max_output: usize) -> Result<Vec<u8>, &'static str> {
    let mut reader = BitReader::new(input);
    // Exact preallocation is safe: callers bound `max_output` by the per-file
    // limit and the declared-ratio check, so a hostile size cannot balloon.
    let mut out = Vec::with_capacity(max_output.min(16 * 1024 * 1024));
    let mut fixed: Option<(Huffman, Huffman)> = None;
    loop {
        let bfinal = reader.read_bits(1)?;
        let btype = reader.read_bits(2)?;
        match btype {
            0 => {
                reader.align_byte();
                let len = reader.read_u16_aligned()? as usize;
                let nlen = reader.read_u16_aligned()?;
                if (len as u16) != !nlen {
                    return Err("corrupt stored block length");
                }
                if out.len().saturating_add(len) > max_output {
                    return Err("deflate output exceeds declared size");
                }
                reader.read_bytes_aligned(len, &mut out)?;
            }
            1 | 2 => {
                let dynamic;
                let (lit_tree, dist_tree) = if btype == 1 {
                    let tables = fixed.get_or_insert_with(fixed_tables);
                    (&tables.0, &tables.1)
                } else {
                    dynamic = dynamic_tables(&mut reader)?;
                    (&dynamic.0, &dynamic.1)
                };
                loop {
                    let sym = lit_tree.decode(&mut reader)?;
                    if sym < 256 {
                        if out.len() >= max_output {
                            return Err("deflate output exceeds declared size");
                        }
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else if sym <= 285 {
                        let idx = (sym - 257) as usize;
                        let length = LEN_BASE[idx] as usize
                            + reader.read_bits(LEN_EXTRA[idx] as u32)? as usize;
                        let dist_sym = dist_tree.decode(&mut reader)? as usize;
                        if dist_sym >= 30 {
                            return Err("invalid distance code");
                        }
                        let dist = DIST_BASE[dist_sym] as usize
                            + reader.read_bits(DIST_EXTRA[dist_sym] as u32)? as usize;
                        if dist == 0 || dist > out.len() {
                            return Err("deflate back-reference before start of output");
                        }
                        if out.len().saturating_add(length) > max_output {
                            return Err("deflate output exceeds declared size");
                        }
                        let start = out.len() - dist;
                        if dist >= length {
                            out.extend_from_within(start..start + length);
                        } else {
                            // Overlapping run (e.g. dist 1 = repeat last byte).
                            for i in 0..length {
                                let byte = out[start + i];
                                out.push(byte);
                            }
                        }
                    } else {
                        return Err("invalid literal/length symbol");
                    }
                }
            }
            _ => return Err("reserved deflate block type"),
        }
        if bfinal != 0 {
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
pub fn make_stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let offset = out.len() as u32;
        let crc = crc32(data);
        let name_bytes = name.as_bytes();
        // Local file header
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // method = store
        out.extend_from_slice(&0u16.to_le_bytes()); // time
        out.extend_from_slice(&0u16.to_le_bytes()); // date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        // Central directory header
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&0u16.to_le_bytes()); // method = store
        central.extend_from_slice(&0u16.to_le_bytes()); // time
        central.extend_from_slice(&0u16.to_le_bytes()); // date
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk start
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attr
        central.extend_from_slice(&0u32.to_le_bytes()); // external attr
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);
    // EOCD
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_paths_match_playground_safety_for_trailing_and_reserved_names() {
        for path in [
            "src/main.rt.",
            "src/main.rs ",
            "src/CON.rs",
            "src/com1.txt",
            "src/lpt9.rs",
            "src/bad\"name.rs",
            "a/bad\x7f.rt",
            "src/main.rs%20",
            "src/main.rt%2e",
            "src/%43%4f%4e.rs",
            "src/%2543%254f%254e.rs",
            "%2e%2e/escape.rt",
            "%252e%252e/escape.rt",
            "..%2fevil.rt",
            "%5cevil.rt",
            "%2fabsolute.rt",
        ] {
            assert!(
                normalize_entry_path(path).is_err(),
                "accepted unsafe {path:?}"
            );
        }
        for path in [
            "src/ok.rs",
            "src/com0.rs",
            "src/lpt0.rs",
            "src/console.rs",
            "src/CON .rs",
        ] {
            assert_eq!(normalize_entry_path(path).unwrap(), path);
        }
    }
    use std::io::Cursor;

    #[test]
    fn stored_zip_roundtrip_and_safety_checks() {
        let bytes = make_stored_zip(&[
            (
                "repo-main/src/main.rt",
                b"#![dialect(Rust)]\nfn main() {}\n",
            ),
            ("repo-main/BUILD.bazel", b"rattle_binary(name = \"app\")\n"),
        ]);
        let mut zip = ZipArchive::open(Cursor::new(bytes), Limits::default()).unwrap();
        assert_eq!(zip.entries().len(), 2);
        assert_eq!(
            zip.read_entry(0).unwrap(),
            b"#![dialect(Rust)]\nfn main() {}\n"
        );

        // Zip slip / path traversal, absolute/UNC, and drive-letter entries rejected
        for bad in [
            "../escape.rt",
            "..\\escape.rt",
            "a/../b.rt",
            "a\\..\\b.rt",
            "/abs.rt",
            "\\abs.rt",
            "\\\\server\\share\\x.rt",
            "C:/x.rt",
            "C:\\x.rt",
            "%2e%2e/escape.rt",
            "%2E%2E/escape.rt",
            "%2fabsolute.rt",
            "a//b.rt",
            "a\\\\b.rt",
        ] {
            let z = make_stored_zip(&[(bad, b"x")]);
            assert!(
                ZipArchive::open(Cursor::new(z), Limits::default()).is_err(),
                "{bad}"
            );
        }

        // Windows backslash separators normalize cleanly and read back identically
        let win_zip = make_stored_zip(&[
            (
                "repo-main\\src\\main.rt",
                b"#![dialect(Rust)]\nfn main() {}\n",
            ),
            ("repo-main\\src\\", b""),
        ]);
        let mut win_archive = ZipArchive::open(Cursor::new(win_zip), Limits::default()).unwrap();
        assert_eq!(win_archive.entries()[0].name, "repo-main/src/main.rt");
        assert!(win_archive.entries()[1].is_dir);
        assert_eq!(
            win_archive.read_entry(0).unwrap(),
            b"#![dialect(Rust)]\nfn main() {}\n"
        );

        // Duplicate entries after backslash normalization are rejected
        let dup_sep = make_stored_zip(&[("a\\b.rt", b"1"), ("a/b.rt", b"2")]);
        assert!(ZipArchive::open(Cursor::new(dup_sep), Limits::default()).is_err());

        // Case-only differences are distinct ZIP entries. Entries are never
        // extracted to disk; `project::migrate` reports case-colliding *output*
        // paths as a located blocker instead of aborting the whole archive.
        let case_pair = make_stored_zip(&[("a/Main.rt", b"1"), ("a/main.rt", b"2")]);
        assert_eq!(
            ZipArchive::open(Cursor::new(case_pair), Limits::default())
                .unwrap()
                .entries()
                .len(),
            2
        );

        // Deeply nested path exceeding MAX_PATH_DEPTH is rejected
        let deep = format!("{}main.rt", "d/".repeat(MAX_PATH_DEPTH));
        let deep_zip = make_stored_zip(&[(&deep, b"fn main() {}")]);
        assert!(ZipArchive::open(Cursor::new(deep_zip), Limits::default()).is_err());

        // Entry count limit enforced
        let z = make_stored_zip(&[("a/1.rt", b"1"), ("a/2.rt", b"2")]);
        assert!(
            ZipArchive::open(
                Cursor::new(z),
                Limits {
                    max_entries: 1,
                    ..Limits::default()
                }
            )
            .is_err()
        );

        // File size limit enforced
        let z = make_stored_zip(&[("a/1.rt", b"1234567890")]);
        let mut archive = ZipArchive::open(
            Cursor::new(z),
            Limits {
                max_file_bytes: 5,
                ..Limits::default()
            },
        )
        .unwrap();
        assert!(archive.read_entry(0).is_err());

        // CRC mismatch rejected
        let mut bad_crc = make_stored_zip(&[("a/1.rt", b"hello")]);
        let pos = bad_crc.windows(5).position(|w| w == b"hello").unwrap();
        bad_crc[pos] ^= 1;
        let mut archive = ZipArchive::open(Cursor::new(bad_crc), Limits::default()).unwrap();
        assert!(archive.read_entry(0).is_err());

        // Symlink entry is marked and refused on read
        let mut sym = make_stored_zip(&[("a/link", b"target")]);
        let cd_pos = sym
            .windows(4)
            .position(|w| w == 0x0201_4b50u32.to_le_bytes())
            .unwrap();
        sym[cd_pos + 40] = 0x00;
        sym[cd_pos + 41] = 0xa0; // S_IFLNK in high 16 bits
        let mut sym_archive = ZipArchive::open(Cursor::new(sym), Limits::default()).unwrap();
        assert!(sym_archive.entries()[0].is_symlink);
        assert!(sym_archive.read_entry(0).is_err());
    }

    #[test]
    fn inflate_fixed_and_dynamic_blocks() {
        // Fixed Huffman compressed "hello hello hello world!" (generated by zlib/python)
        // Stored block: bfinal=1, btype=0, len=5, nlen=!5, "hello"
        let stored = [0x01u8, 0x05, 0x00, 0xfa, 0xff, b'h', b'e', b'l', b'l', b'o'];
        assert_eq!(inflate_raw(&stored, 16).unwrap(), b"hello");
        // Declared max_output smaller than actual output rejects (zip bomb guard)
        assert!(inflate_raw(&stored, 3).is_err());

        // Real RFC 1951 fixed Huffman deflate stream for "hello hello hello world!\n"
        let fixed_hello: &[u8] = &[
            0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0x57, 0xc8, 0x40, 0x22, 0xcb, 0xf3, 0x8b, 0x72, 0x52,
            0x14, 0xb9, 0x00,
        ];
        assert_eq!(
            inflate_raw(fixed_hello, 64).unwrap(),
            b"hello hello hello world!\n"
        );

        // Real RFC 1951 dynamic Huffman deflate stream
        let dynamic_bytes: &[u8] = &[
            0xed, 0xcf, 0xd7, 0x42, 0x81, 0x01, 0x00, 0x06, 0xd0, 0xdf, 0xce, 0x56, 0x64, 0x96,
            0x24, 0xa2, 0xb2, 0xca, 0x4a, 0x32, 0x22, 0x44, 0x44, 0x51, 0x24, 0x65, 0x36, 0x8c,
            0x42, 0xb6, 0xc2, 0xab, 0xfb, 0xde, 0xc2, 0x8d, 0xeb, 0x73, 0x75, 0x08, 0x6d, 0xac,
            0x2d, 0x72, 0xbd, 0x51, 0x8f, 0xee, 0x7a, 0x52, 0x4f, 0x65, 0xc3, 0xf8, 0x30, 0xda,
            0xb9, 0xfa, 0xe0, 0x9c, 0x3e, 0xfd, 0xa9, 0x42, 0x0d, 0x81, 0x3d, 0xbf, 0xd0, 0x44,
            0x7f, 0xc0, 0x14, 0x7d, 0xe2, 0x17, 0xcc, 0x30, 0xdc, 0x0f, 0xc1, 0x6c, 0xcb, 0xe3,
            0x14, 0xcc, 0xb7, 0x3d, 0xcf, 0xc1, 0xc2, 0xf3, 0x57, 0x32, 0x58, 0x72, 0x59, 0xa6,
            0x83, 0x15, 0xfe, 0x77, 0x16, 0x78, 0xef, 0xba, 0xce, 0x03, 0x1f, 0xdc, 0x7c, 0x6f,
            0x81, 0x75, 0xf1, 0xae, 0x18, 0x7c, 0x92, 0x1a, 0xc8, 0xc1, 0xe6, 0xcc, 0x44, 0x09,
            0xb6, 0xe6, 0x66, 0x6a, 0xb0, 0xb3, 0x40, 0x3a, 0x04, 0xbb, 0x4b, 0xb4, 0x63, 0xb0,
            0xaf, 0xc6, 0x34, 0x81, 0x83, 0x5f, 0xdc, 0x33, 0x70, 0xa4, 0xb5, 0xe9, 0x00, 0xdf,
            0x76, 0xb6, 0x2f, 0xc0, 0xc9, 0xbe, 0xcc, 0x0b, 0x4e, 0x8f, 0x77, 0x03, 0xe0, 0xec,
            0xff, 0x7e, 0x18, 0xfc, 0x42, 0x68, 0x63, 0xe0, 0x22, 0x02, 0xe0, 0x2a, 0x02, 0xe0,
            0x4f, 0x04, 0xc0, 0x4d, 0x04, 0x88, 0xf5, 0x6f, 0x25, 0xbf, 0x25,
        ];
        let expected: Vec<u8> = (0..600)
            .map(|i| ((i * 37 + (i / 7)) & 0x7f) as u8)
            .collect();
        assert_eq!(inflate_raw(dynamic_bytes, 600).unwrap(), expected);
    }

    #[test]
    fn zip64_entry_count_u64_bounds_and_forged_cd_count_rejected() {
        // Construct a minimal ZIP64 archive claiming entry_count = (1u64 << 32) + 1.
        // On 32-bit targets, `entry_count as usize` would truncate to `1` and bypass
        // `max_entries`, whereas u64 comparison rejects it deterministically.
        let mut zip64 = Vec::new();
        let zip64_eocd_offset = zip64.len() as u64;
        let overflow_entries: u64 = (1u64 << 32) + 1;
        // ZIP64 EOCD record (56 bytes)
        zip64.extend_from_slice(&0x0606_4b50u32.to_le_bytes());
        zip64.extend_from_slice(&44u64.to_le_bytes()); // size of remaining record
        zip64.extend_from_slice(&45u16.to_le_bytes()); // version made by
        zip64.extend_from_slice(&45u16.to_le_bytes()); // version needed
        zip64.extend_from_slice(&0u32.to_le_bytes()); // disk number
        zip64.extend_from_slice(&0u32.to_le_bytes()); // cd disk
        zip64.extend_from_slice(&overflow_entries.to_le_bytes());
        zip64.extend_from_slice(&overflow_entries.to_le_bytes());
        zip64.extend_from_slice(&0u64.to_le_bytes()); // cd_size
        zip64.extend_from_slice(&0u64.to_le_bytes()); // cd_offset
        // ZIP64 EOCD locator (20 bytes)
        zip64.extend_from_slice(&0x0706_4b50u32.to_le_bytes());
        zip64.extend_from_slice(&0u32.to_le_bytes());
        zip64.extend_from_slice(&zip64_eocd_offset.to_le_bytes());
        zip64.extend_from_slice(&1u32.to_le_bytes());
        // Standard EOCD pointing to ZIP64 (22 bytes)
        zip64.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        zip64.extend_from_slice(&0u16.to_le_bytes());
        zip64.extend_from_slice(&0u16.to_le_bytes());
        zip64.extend_from_slice(&0xFFFFu16.to_le_bytes());
        zip64.extend_from_slice(&0xFFFFu16.to_le_bytes());
        zip64.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        zip64.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        zip64.extend_from_slice(&0u16.to_le_bytes());

        let err = ZipArchive::open(Cursor::new(zip64), Limits::default())
            .err()
            .expect("must reject entry_count > u32::MAX");
        assert!(err.contains("exceeds entry limit"), "{err}");

        // Forged entry count within `max_entries` (e.g. 50,000) on a tiny central
        // directory must be rejected before pre-allocating entries/seen buffers.
        let mut forged = make_stored_zip(&[("a.rt", b"fn main() {}")]);
        let eocd_start = forged.len() - 22;
        forged[eocd_start + 8..eocd_start + 10].copy_from_slice(&50_000u16.to_le_bytes());
        forged[eocd_start + 10..eocd_start + 12].copy_from_slice(&50_000u16.to_le_bytes());
        let forged_err = ZipArchive::open(Cursor::new(forged), Limits::default())
            .err()
            .expect("must reject forged entry count exceeding cd_size / 46");
        assert!(
            forged_err.contains("corrupt ZIP central directory entry count"),
            "{forged_err}"
        );
    }
}
