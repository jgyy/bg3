//! Symbols and imports of the game's own executable, a Mach-O image, read where dyld mapped it.
//!
//! The macOS build is not stripped: its symbol table names the functions and data of the libraries linked into it
//! (Noesis above all). [`lookup`] finds them there. A Mach-O symbol has no size, so a symbol's size is the distance
//! to the next symbol of its section.
//!
//! macOS binds each image to the libraries it names (two-level namespaces): a function the bridge defines under the
//! C library's name is nobody's but the bridge's. So the bridge puts itself in front of what the game imports by
//! rewriting the game's own table of imported pointers ([`rebind`]): the lazy and the non-lazy symbol pointers of
//! the executable, which the indirect symbol table names one by one. Only the game's own calls are redirected: the
//! system's libraries go on calling one another as before.

use std::collections::HashMap;
use std::ffi::{c_char, CStr};

/// One symbol: its address in the running process and its size in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Symbol {
    /// the address in this process
    pub addr: usize,
    /// the size in bytes: up to the next symbol of its section (0 when it is the last)
    pub size: usize,
}

/// `MH_MAGIC_64`.
const MAGIC_64: u32 = 0xfeed_facf;
/// `MH_EXECUTE`: the file type of a program (not of a library).
const EXECUTABLE: u32 = 0x2;
/// `LC_SEGMENT_64`.
const LC_SEGMENT_64: u32 = 0x19;
/// `LC_SYMTAB`.
const LC_SYMTAB: u32 = 0x2;
/// `LC_DYSYMTAB`.
const LC_DYSYMTAB: u32 = 0xb;
/// The bits of a section's flags that tell its type.
const SECTION_TYPE: u32 = 0xff;
/// `S_NON_LAZY_SYMBOL_POINTERS`.
const NON_LAZY_POINTERS: u32 = 0x6;
/// `S_LAZY_SYMBOL_POINTERS`.
const LAZY_POINTERS: u32 = 0x7;
/// `INDIRECT_SYMBOL_LOCAL | INDIRECT_SYMBOL_ABS`: an entry of the indirect symbol table that names no symbol.
const INDIRECT_NO_SYMBOL: u32 = 0x8000_0000 | 0x4000_0000;
/// `N_STAB`: the bits of a symbol's type that mark a debugger's entry.
const N_STAB: u8 = 0xe0;
/// `N_TYPE`: the bits of a symbol's type that tell where it is defined.
const N_TYPE: u8 = 0x0e;
/// `N_SECT`: defined in a section of this image.
const N_SECT: u8 = 0x0e;
/// `VM_PROT_READ`.
const VM_PROT_READ: i32 = 0x1;
/// `VM_PROT_WRITE`.
const VM_PROT_WRITE: i32 = 0x2;
/// `VM_PROT_COPY`: make the pages the process's own before they are written.
const VM_PROT_COPY: i32 = 0x10;

/// `struct mach_header_64`.
#[repr(C)]
struct Header {
    /// `MH_MAGIC_64`
    magic: u32,
    /// the processor
    cputype: i32,
    /// its kind
    cpusubtype: i32,
    /// executable, library ...
    filetype: u32,
    /// how many load commands follow
    ncmds: u32,
    /// their size in bytes
    sizeofcmds: u32,
    /// flags
    flags: u32,
    /// padding
    reserved: u32,
}

/// The start of every load command.
#[repr(C)]
struct LoadCommand {
    /// which command
    cmd: u32,
    /// its size in bytes
    cmdsize: u32,
}

/// `struct segment_command_64`.
#[repr(C)]
struct Segment {
    /// `LC_SEGMENT_64`
    cmd: u32,
    /// its size in bytes, sections included
    cmdsize: u32,
    /// the segment's name
    segname: [u8; 16],
    /// where it is linked to
    vmaddr: u64,
    /// its size in memory
    vmsize: u64,
    /// where it is in the file
    fileoff: u64,
    /// its size in the file
    filesize: u64,
    /// the most it may be protected to
    maxprot: i32,
    /// how it is protected at first
    initprot: i32,
    /// how many sections follow
    nsects: u32,
    /// flags
    flags: u32,
}

/// `struct section_64`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Section {
    /// the section's name
    sectname: [u8; 16],
    /// its segment's name
    segname: [u8; 16],
    /// where it is linked to
    addr: u64,
    /// its size in bytes
    size: u64,
    /// where it is in the file
    offset: u32,
    /// its alignment
    align: u32,
    /// its relocations' place
    reloff: u32,
    /// how many relocations
    nreloc: u32,
    /// its type and attributes
    flags: u32,
    /// for symbol pointers: the index of its first entry in the indirect symbol table
    reserved1: u32,
    /// for stubs: the size of one
    reserved2: u32,
    /// padding
    reserved3: u32,
}

/// `struct symtab_command`.
#[repr(C)]
struct Symtab {
    /// `LC_SYMTAB`
    cmd: u32,
    /// its size in bytes
    cmdsize: u32,
    /// the symbols' place in the file
    symoff: u32,
    /// how many symbols
    nsyms: u32,
    /// the strings' place in the file
    stroff: u32,
    /// the strings' size
    strsize: u32,
}

/// `struct nlist_64`.
#[repr(C)]
struct Nlist {
    /// the name's place among the strings
    strx: u32,
    /// its type
    kind: u8,
    /// the section it is defined in (from 1)
    sect: u8,
    /// more on it
    desc: u16,
    /// its address as linked
    value: u64,
}

extern "C" {
    /// How many images dyld has loaded.
    fn _dyld_image_count() -> u32;
    /// The header of the image dyld loaded as number `index`.
    fn _dyld_get_image_header(index: u32) -> *const Header;
    /// How far that image was moved from where it was linked to.
    fn _dyld_get_image_vmaddr_slide(index: u32) -> isize;
    /// This task's port.
    static mach_task_self_: u32;
    /// Changes how a range of this task's memory is protected.
    fn vm_protect(task: u32, address: usize, size: usize, set_maximum: i32, protection: i32) -> i32;
}

/// The main executable as dyld mapped it.
struct Image {
    /// how far it was moved from where it was linked to
    slide: usize,
    /// the symbols
    symbols: &'static [Nlist],
    /// the strings the symbols' names are in
    strings: &'static [u8],
    /// the indirect symbol table: for each imported pointer, the index of its symbol
    indirect: &'static [u32],
    /// the sections that hold imported pointers
    pointers: Vec<Section>,
}

impl Image {
    /// Reads the main executable's load commands. (The executable is not always the first image: a library
    /// inserted into the program is listed before it.)
    ///
    /// # Safety
    /// Only reads what dyld mapped, which stays mapped for the life of the process.
    unsafe fn main() -> Option<Image> {
        let index = (0.._dyld_image_count()).find(|i| _dyld_get_image_header(*i).as_ref().is_some_and(|h| h.magic == MAGIC_64 && h.filetype == EXECUTABLE))?;
        let header = _dyld_get_image_header(index);
        let slide = _dyld_get_image_vmaddr_slide(index) as usize;
        let mut command = header.add(1) as *const LoadCommand;
        // (What the file holds past its segments' data is mapped with `__LINKEDIT`: file offset 0 would be here.)
        let (mut linkedit, mut symtab, mut indirect, mut pointers) = (None, None, None, Vec::new());
        for _ in 0..(*header).ncmds {
            match (*command).cmd {
                LC_SEGMENT_64 => {
                    let segment = &*(command as *const Segment);
                    if segment.segname.starts_with(b"__LINKEDIT\0") {
                        linkedit = Some(slide.wrapping_add(segment.vmaddr as usize).wrapping_sub(segment.fileoff as usize));
                    }
                    let sections = std::slice::from_raw_parts((command as *const Segment).add(1) as *const Section, segment.nsects as usize);
                    pointers.extend(sections.iter().filter(|s| matches!(s.flags & SECTION_TYPE, NON_LAZY_POINTERS | LAZY_POINTERS)).copied());
                }
                LC_SYMTAB => {
                    let table = &*(command as *const Symtab);
                    symtab = Some((table.symoff as usize, table.nsyms as usize, table.stroff as usize, table.strsize as usize));
                }
                LC_DYSYMTAB => {
                    // (`indirectsymoff` and `nindirectsyms` are the fifteenth and sixteenth words of the command.)
                    let words = command as *const u32;
                    indirect = Some((*words.add(14) as usize, *words.add(15) as usize));
                }
                _ => {}
            }
            command = (command as *const u8).add((*command).cmdsize as usize) as *const LoadCommand;
        }
        let (base, (symoff, nsyms, stroff, strsize)) = (linkedit?, symtab?);
        let (indirect_at, indirect_count) = indirect.unwrap_or((0, 0));
        Some(Image {
            slide,
            symbols: std::slice::from_raw_parts((base + symoff) as *const Nlist, nsyms),
            strings: std::slice::from_raw_parts((base + stroff) as *const u8, strsize),
            indirect: std::slice::from_raw_parts((base + indirect_at) as *const u32, indirect_count),
            pointers,
        })
    }

    /// The name of `symbol`, without the underscore every C name is given (None for a name that is not there).
    fn name(&self, symbol: &Nlist) -> Option<&'static [u8]> {
        let rest: &'static [u8] = self.strings.get(symbol.strx as usize..)?;
        // SAFETY: the string table ends in a NUL, and `rest` lies inside it.
        let name = unsafe { CStr::from_ptr(rest.as_ptr() as *const c_char) }.to_bytes();
        name.strip_prefix(b"_")
    }

    /// Finds `names` among the symbols this image defines.
    fn find(&self, names: &[&str]) -> HashMap<String, Symbol> {
        let wanted: HashMap<&[u8], &str> = names.iter().map(|n| (n.as_bytes(), *n)).collect();
        let defined = |s: &Nlist| s.kind & N_STAB == 0 && s.kind & N_TYPE == N_SECT;
        let mut found: HashMap<String, (u8, u64)> = HashMap::new();
        for symbol in self.symbols.iter().filter(|s| defined(s)) {
            let Some(name) = self.name(symbol).and_then(|n| wanted.get(n)) else { continue };
            found.entry(name.to_string()).or_insert((symbol.sect, symbol.value));
        }
        // A symbol reaches to the next one of its section.
        let mut next: HashMap<&str, u64> = HashMap::new();
        for symbol in self.symbols.iter().filter(|s| defined(s)) {
            for (name, (sect, value)) in &found {
                if symbol.sect == *sect && symbol.value > *value && next.get(name.as_str()).is_none_or(|n| symbol.value < *n) {
                    next.insert(name.as_str(), symbol.value);
                }
            }
        }
        found.iter().map(|(name, (_, value))| (name.clone(), Symbol { addr: self.slide.wrapping_add(*value as usize), size: next.get(name.as_str()).map_or(0, |n| (n - value) as usize) })).collect()
    }

    /// Points each import named in `hooks` at its replacement; how many pointers were rewritten.
    ///
    /// # Safety
    /// Each replacement must be a function of its import's own signature.
    unsafe fn rebind(&self, hooks: &[(&str, usize)]) -> usize {
        let mut rewritten = 0;
        for section in &self.pointers {
            let slots = self.slide.wrapping_add(section.addr as usize);
            for i in 0..(section.size / 8) as usize {
                let Some(&index) = self.indirect.get(section.reserved1 as usize + i) else { break };
                if index & INDIRECT_NO_SYMBOL != 0 {
                    continue;
                }
                let Some(name) = self.symbols.get(index as usize).and_then(|s| self.name(s)) else { continue };
                if let Some((_, replacement)) = hooks.iter().find(|(import, _)| import.as_bytes() == name) {
                    if write_word(slots + 8 * i, *replacement) {
                        rewritten += 1;
                    }
                }
            }
        }
        rewritten
    }
}

/// Writes `value` into the word at `addr`, read-only or not (its pages are made the process's own and writable
/// first, and left so: what is written is read by the game for as long as it runs).
pub fn write_word(addr: usize, value: usize) -> bool {
    // SAFETY: sysconf has no preconditions.
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as usize;
    let start = addr & !(page - 1);
    // SAFETY: the page is mapped (the caller read the word's place from the image's own tables); one aligned word is
    // written once it is writable.
    unsafe {
        if vm_protect(mach_task_self_, start, page, 0, VM_PROT_READ | VM_PROT_WRITE | VM_PROT_COPY) != 0 {
            crate::log!("macho: the page at {start:#x} cannot be written");
            return false;
        }
        std::ptr::write_volatile(addr as *mut usize, value);
    }
    true
}

/// Finds `names` in the running game's executable: each found name's address in this process, and its size.
pub fn lookup(names: &[&str]) -> std::io::Result<HashMap<String, Symbol>> {
    // SAFETY: the main executable's own tables, mapped for the life of the process.
    let image = unsafe { Image::main() }.ok_or_else(|| std::io::Error::other("the executable is no 64-bit Mach-O image"))?;
    Ok(image.find(names))
}

/// Points the executable's imports named in `hooks` (each a C name and its replacement's address) at the
/// replacements; how many pointers were rewritten. An import the executable calls from several places has several.
///
/// # Safety
/// Each replacement must be a function of its import's own signature.
pub unsafe fn rebind(hooks: &[(&str, usize)]) -> usize {
    match Image::main() {
        Some(image) => image.rebind(hooks),
        None => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_symbol_of_the_test_binary_itself() {
        // `main` is in every test binary's symbol table.
        let found = lookup(&["main", "no_such_symbol_here"]).unwrap();
        assert!(found.contains_key("main"));
        assert!(found["main"].addr > 0x1_0000_0000, "past the zero page, where an executable is mapped");
        assert!(!found.contains_key("no_such_symbol_here"));
    }

    /// What the test below has the test binary call in place of `getppid`.
    extern "C" fn no_parent() -> libc::pid_t {
        -7
    }

    #[test]
    fn an_import_of_the_executable_is_pointed_elsewhere() {
        // SAFETY: getppid takes nothing and answers a pid, like its replacement.
        unsafe {
            assert!(libc::getppid() > 0);
            assert!(rebind(&[("getppid", no_parent as *const () as usize)]) >= 1);
            assert_eq!(libc::getppid(), -7);
            assert_eq!(rebind(&[("no_such_import_here", no_parent as *const () as usize)]), 0);
        }
    }
}
