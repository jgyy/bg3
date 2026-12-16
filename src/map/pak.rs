//! The game's packages (`Data/*.pak`, Larian's LSPK version 18): the list of the files a package holds, and a file's
//! bytes.
//!
//! A package starts with a header (`LSPK`, the version, where the file list is, a priority: a patch's files replace
//! the same files of the packages before it). The file list is one LZ4 block of 272-byte entries: the file's path,
//! where its bytes are, how they are packed (not at all, zlib or LZ4) and their sizes.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// The package version this reads.
const VERSION: u32 = 18;
/// The size of one entry of the file list.
const ENTRY: usize = 272;
/// The largest file list read (entries): a package of the game's holds under 200,000 files.
const MAX_ENTRIES: usize = 2_000_000;
/// The largest file read out of a package.
const MAX_FILE: usize = 512 << 20;

/// Why a package could not be read.
#[derive(Debug, thiserror::Error)]
pub enum PakError {
    /// The file could not be read.
    #[error("{0}: {1}")]
    Io(PathBuf, std::io::Error),
    /// The file is no package this reads.
    #[error("{0} is not an LSPK version {VERSION} package")]
    NotAPackage(PathBuf),
    /// A part of the package is damaged or packed in a way this does not read.
    #[error("{0}: {1}")]
    Damaged(PathBuf, String),
}

/// A file of a package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// its path inside the package (`Mods/Gustav/Levels/...`)
    pub name: String,
    /// where its bytes start
    offset: u64,
    /// which part of the package holds them (0: the package itself)
    part: u8,
    /// how they are packed: 0 not at all, 1 zlib, 2 LZ4
    method: u8,
    /// how many bytes are stored
    stored: u32,
    /// how many bytes the file has
    size: u32,
}

/// A package: its file list, read once.
#[derive(Debug)]
pub struct Pak {
    /// the package's path
    path: PathBuf,
    /// its files
    pub entries: Vec<Entry>,
    /// its priority (a higher one replaces the same file of a lower one)
    pub priority: u8,
}

/// A little-endian `u32` at `at` (0 past the end).
pub(crate) fn u32_at(bytes: &[u8], at: usize) -> u32 {
    bytes.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// A little-endian `u16` at `at` (0 past the end).
pub(crate) fn u16_at(bytes: &[u8], at: usize) -> u16 {
    bytes.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
}

/// Unpacks an LZ4 block of `size` bytes.
pub(crate) fn unlz4(packed: &[u8], size: usize) -> Result<Vec<u8>, String> {
    lz4_flex::block::decompress(packed, size).map_err(|e| format!("LZ4: {e}"))
}

/// Unpacks a zlib stream.
pub(crate) fn unzlib(packed: &[u8]) -> Result<Vec<u8>, String> {
    miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(packed, MAX_FILE).map_err(|e| format!("zlib: {e}"))
}

impl Pak {
    /// Reads the file list of the package at `path`.
    pub fn open(path: &Path) -> Result<Pak, PakError> {
        let io = |e| PakError::Io(path.to_path_buf(), e);
        let damaged = |why: String| PakError::Damaged(path.to_path_buf(), why);
        let mut file = File::open(path).map_err(io)?;
        let mut head = [0u8; 40];
        file.read_exact(&mut head).map_err(|_| PakError::NotAPackage(path.to_path_buf()))?;
        if &head[..4] != b"LSPK" || u32_at(&head, 4) != VERSION {
            return Err(PakError::NotAPackage(path.to_path_buf()));
        }
        let list_at = u64::from(u32_at(&head, 8)) | u64::from(u32_at(&head, 12)) << 32;
        let priority = head[21];
        file.seek(SeekFrom::Start(list_at)).map_err(io)?;
        let mut counts = [0u8; 8];
        file.read_exact(&mut counts).map_err(io)?;
        let (count, packed) = (u32_at(&counts, 0) as usize, u32_at(&counts, 4) as usize);
        if count > MAX_ENTRIES {
            return Err(damaged(format!("a file list of {count} entries")));
        }
        let mut list = vec![0u8; packed];
        file.read_exact(&mut list).map_err(io)?;
        let list = unlz4(&list, count * ENTRY).map_err(damaged)?;
        let entries = list
            .as_chunks::<ENTRY>()
            .0
            .iter()
            .map(|e| {
                let end = e[..256].iter().position(|&b| b == 0).unwrap_or(256);
                Entry {
                    name: String::from_utf8_lossy(&e[..end]).into_owned(),
                    offset: u64::from(u32_at(e, 256)) | u64::from(u16_at(e, 260)) << 32,
                    part: e[262],
                    method: e[263] & 0x0f,
                    stored: u32_at(e, 264),
                    size: u32_at(e, 268),
                }
            })
            .collect();
        Ok(Pak { path: path.to_path_buf(), entries, priority })
    }

    /// The file named `name`, if the package holds it.
    pub fn find(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.name == name)
    }

    /// The bytes of a file of this package.
    pub fn read(&self, entry: &Entry) -> Result<Vec<u8>, PakError> {
        // A package too big for one file goes on in `NAME_1.pak`, `NAME_2.pak` ...
        let path = match entry.part {
            0 => self.path.clone(),
            n => self.path.with_file_name(format!("{}_{n}.pak", self.path.file_stem().and_then(|s| s.to_str()).unwrap_or_default())),
        };
        let io = |e| PakError::Io(path.clone(), e);
        let damaged = |why: String| PakError::Damaged(path.clone(), format!("{}: {why}", entry.name));
        if entry.stored as usize > MAX_FILE || entry.size as usize > MAX_FILE {
            return Err(damaged("too big".into()));
        }
        let mut file = File::open(&path).map_err(io)?;
        file.seek(SeekFrom::Start(entry.offset)).map_err(io)?;
        let mut stored = vec![0u8; entry.stored as usize];
        file.read_exact(&mut stored).map_err(io)?;
        match entry.method {
            0 => Ok(stored),
            _ if entry.size == 0 => Ok(stored),
            1 => unzlib(&stored).map_err(damaged),
            2 => unlz4(&stored, entry.size as usize).map_err(damaged),
            3 => {
                let mut whole = Vec::with_capacity(entry.size as usize);
                let mut frame = ruzstd::decoding::StreamingDecoder::new(stored.as_slice()).map_err(|e| damaged(e.to_string()))?;
                frame.read_to_end(&mut whole).map_err(|e| damaged(e.to_string()))?;
                Ok(whole)
            }
            other => Err(damaged(format!("packed by method {other}, which this does not read"))),
        }
    }
}

/// Where the game in `game_dir` keeps its packages: its `Data` folder, which the macOS build has inside its
/// application bundle.
pub fn data_dir(game_dir: &Path) -> PathBuf {
    let bundled = game_dir.join("Baldur's Gate 3.app/Contents/Data");
    if bundled.is_dir() {
        bundled
    } else {
        game_dir.join("Data")
    }
}

/// The packages in the game's `Data` folder that open (their continuations and what is no package are passed over).
pub fn packages(data_dir: &Path) -> Vec<Pak> {
    let Ok(dir) = std::fs::read_dir(data_dir) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "pak")).collect();
    paths.sort();
    paths.iter().filter_map(|p| Pak::open(p).ok()).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;

    /// Writes a package holding `files` (name, bytes; each LZ4-packed when `pack`), with `priority`.
    pub(crate) fn write_package(path: &Path, files: &[(&str, Vec<u8>)], priority: u8, pack: bool) {
        let mut body = vec![0u8; 40];
        let mut list = Vec::new();
        for (name, bytes) in files {
            let stored = if pack { lz4_flex::block::compress(bytes) } else { bytes.clone() };
            let mut e = vec![0u8; ENTRY];
            e[..name.len()].copy_from_slice(name.as_bytes());
            e[256..260].copy_from_slice(&(body.len() as u32).to_le_bytes());
            e[263] = if pack { 2 } else { 0 };
            e[264..268].copy_from_slice(&(stored.len() as u32).to_le_bytes());
            e[268..272].copy_from_slice(&(if pack { bytes.len() as u32 } else { 0 }).to_le_bytes());
            list.extend(e);
            body.extend(stored);
        }
        let list_at = body.len() as u64;
        let packed = lz4_flex::block::compress(&list);
        body.extend((files.len() as u32).to_le_bytes());
        body.extend((packed.len() as u32).to_le_bytes());
        body.extend(packed);
        body[..4].copy_from_slice(b"LSPK");
        body[4..8].copy_from_slice(&VERSION.to_le_bytes());
        body[8..16].copy_from_slice(&list_at.to_le_bytes());
        body[21] = priority;
        File::create(path).unwrap().write_all(&body).unwrap();
    }

    #[test]
    fn a_package_lists_and_hands_out_its_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Test.pak");
        let text = b"a goal of the story, a goal of the story, a goal of the story".to_vec();
        write_package(&path, &[("Mods/Test/a.txt", text.clone()), ("Mods/Test/b.bin", vec![7, 8, 9])], 3, true);
        let pak = Pak::open(&path).unwrap();
        assert_eq!(pak.priority, 3);
        assert_eq!(pak.entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["Mods/Test/a.txt", "Mods/Test/b.bin"]);
        assert_eq!(pak.read(pak.find("Mods/Test/a.txt").unwrap()).unwrap(), text);
        assert_eq!(pak.read(pak.find("Mods/Test/b.bin").unwrap()).unwrap(), [7, 8, 9]);
        assert!(pak.find("Mods/Test/none").is_none());
        // Stored as it is, too.
        write_package(&path, &[("x", vec![1, 2, 3])], 0, false);
        let pak = Pak::open(&path).unwrap();
        assert_eq!(pak.read(&pak.entries[0]).unwrap(), [1, 2, 3]);
    }

    #[test]
    fn what_is_no_package_is_refused_and_passed_over() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Textures_1.pak"), b"the second part of a package has no header").unwrap();
        assert!(matches!(Pak::open(&dir.path().join("Textures_1.pak")), Err(PakError::NotAPackage(_))));
        write_package(&dir.path().join("Real.pak"), &[("f", vec![1])], 0, true);
        assert_eq!(packages(dir.path()).len(), 1);
        assert!(packages(&dir.path().join("none")).is_empty());
    }
}
