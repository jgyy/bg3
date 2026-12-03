//! Symbols of the game's own executable.
//!
//! The native Linux build is not stripped: its symbol table names the functions and data of the libraries linked into
//! it (Noesis, the UI library, above all), though not Larian's own code. Those are local symbols, invisible to
//! `dlsym`, so the bridge reads the table from `/proc/self/exe` and adds the executable's load address.

use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// One symbol: its address in the running process and its size in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Symbol {
    /// the address in this process
    pub addr: usize,
    /// the size in bytes (0 when the table does not say)
    pub size: usize,
}

/// `SHT_SYMTAB`.
const SHT_SYMTAB: u32 = 2;

/// Reads `len` bytes at `offset`.
fn read_at(f: &mut File, offset: u64, len: usize) -> std::io::Result<Vec<u8>> {
    let mut buf = vec![0; len];
    f.seek(SeekFrom::Start(offset))?;
    f.read_exact(&mut buf)?;
    Ok(buf)
}

/// A little-endian `u16` at `at`.
fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

/// A little-endian `u32` at `at`.
fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// A little-endian `u64` at `at`.
fn u64_at(b: &[u8], at: usize) -> u64 {
    let mut a = [0; 8];
    a.copy_from_slice(&b[at..at + 8]);
    u64::from_le_bytes(a)
}

/// Finds `names` in the symbol table of the ELF file at `path`: each found name with its value (the link-time
/// address) and size.
pub fn read_symbols(path: &Path, names: &[&str]) -> std::io::Result<HashMap<String, (u64, u64)>> {
    let mut f = File::open(path)?;
    let header = read_at(&mut f, 0, 64)?;
    if &header[0..4] != b"\x7fELF" || header[4] != 2 {
        return Err(std::io::Error::other("not a 64-bit ELF file"));
    }
    let (shoff, shentsize, shnum) = (u64_at(&header, 0x28), u16_at(&header, 0x3a) as usize, u16_at(&header, 0x3c) as usize);
    let sections = read_at(&mut f, shoff, shentsize * shnum)?;
    let section = |i: usize| -> (u32, u64, u64, u32) {
        let s = &sections[i * shentsize..(i + 1) * shentsize];
        (u32_at(s, 4), u64_at(s, 0x18), u64_at(s, 0x20), u32_at(s, 0x28))
    };
    let mut found = HashMap::new();
    for i in 0..shnum {
        let (kind, offset, size, link) = section(i);
        if kind != SHT_SYMTAB || (link as usize) >= shnum {
            continue;
        }
        let (_, str_offset, str_size, _) = section(link as usize);
        let symtab = read_at(&mut f, offset, size as usize)?;
        let strtab = read_at(&mut f, str_offset, str_size as usize)?;
        for sym in symtab.as_chunks::<24>().0 {
            let name_at = u32_at(sym, 0) as usize;
            let Some(rest) = strtab.get(name_at..) else { continue };
            let end = rest.iter().position(|&c| c == 0).unwrap_or(rest.len());
            let Ok(name) = std::str::from_utf8(&rest[..end]) else { continue };
            if names.contains(&name) && !found.contains_key(name) {
                found.insert(name.to_string(), (u64_at(sym, 8), u64_at(sym, 16)));
            }
        }
    }
    Ok(found)
}

/// The load address of the main executable (what its link-time addresses are offset by).
pub fn load_bias() -> usize {
    /// Notes the first object `dl_iterate_phdr` reports: the main executable.
    unsafe extern "C" fn first(info: *mut libc::dl_phdr_info, _size: usize, data: *mut c_void) -> c_int {
        // SAFETY: called by dl_iterate_phdr with a valid info and our `usize` slot.
        unsafe { *(data as *mut usize) = (*info).dlpi_addr as usize };
        1
    }
    let mut bias = 0usize;
    // SAFETY: the callback writes one usize into `bias` and stops the iteration.
    unsafe { libc::dl_iterate_phdr(Some(first), &mut bias as *mut usize as *mut c_void) };
    bias
}

/// Finds `names` in the running game's executable: each found name's address in this process.
pub fn lookup(names: &[&str]) -> std::io::Result<HashMap<String, Symbol>> {
    let bias = load_bias();
    let raw = read_symbols(Path::new("/proc/self/exe"), names)?;
    Ok(raw.into_iter().map(|(k, (value, size))| (k, Symbol { addr: bias + value as usize, size: size as usize })).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_symbol_of_the_test_binary_itself() {
        let exe = std::env::current_exe().unwrap();
        // `main` is in every test binary's symbol table.
        let found = read_symbols(&exe, &["main", "no_such_symbol_here"]).unwrap();
        assert!(found.contains_key("main"));
        assert!(!found.contains_key("no_such_symbol_here"));
    }

    #[test]
    fn the_running_address_matches_the_function() {
        let found = lookup(&["main"]).unwrap();
        assert!(found["main"].addr > load_bias());
    }
}
