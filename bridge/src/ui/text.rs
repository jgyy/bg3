//! Text a `TextBlock` shows through inlines (runs of formatted text) rather than its `Text` property: the game's
//! dialog answers, among others.
//!
//! The inlines are read without calling anything that could change the element: the inline collection is a field
//! of the `TextBlock` (and of a `Span`), and a collection keeps its items in an array with a count. The offsets of
//! those fields are read from the game's own accessor functions when the bridge starts, so a game update that moves
//! them is followed. On x86-64 `GetInlines` ends in `mov rax, [rbx + disp32]`, `BaseCollection::Count` is
//! `mov eax, [rdi + disp8]` and `GetComponent` loads the array with `mov rax, [rsi + disp8]`; on ARM64 they are
//! `ldr x0, [x19, #offset]`, `ldr w0, [x0, #offset]` and `ldr x8, [x0, #offset]`.

/// Where the inline text's parts live.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Layout {
    /// the inline collection's field in a `TextBlock`
    pub text_block_inlines: usize,
    /// the inline collection's field in a `Span`
    pub span_inlines: usize,
    /// a collection's item array
    pub items: usize,
    /// a collection's item count
    pub count: usize,
}

/// The 32-bit displacement of the first `mov rax, [rbx + disp32]` (`48 8b 83`) in `code`.
pub fn mov_rax_rbx_disp32(code: &[u8]) -> Option<usize> {
    code.windows(7).find(|w| w[..3] == [0x48, 0x8b, 0x83]).map(|w| u32::from_le_bytes([w[3], w[4], w[5], w[6]]) as usize)
}

/// The 8-bit displacement of the first `mov eax, [rdi + disp8]` (`8b 47`) in `code`.
pub fn mov_eax_rdi_disp8(code: &[u8]) -> Option<usize> {
    code.windows(3).find(|w| w[..2] == [0x8b, 0x47]).map(|w| w[2] as usize)
}

/// The 8-bit displacement of the first `mov rax, [rsi + disp8]` (`48 8b 46`) in `code`.
pub fn mov_rax_rsi_disp8(code: &[u8]) -> Option<usize> {
    code.windows(4).find(|w| w[..3] == [0x48, 0x8b, 0x46]).map(|w| w[3] as usize)
}

/// The offset of the first ARM64 `ldr` of register `to` from `[from, #offset]` in `code`: a 64-bit load (`wide`:
/// `x` registers, the offset counted in eights) or a 32-bit one (`w`, in fours).
pub fn ldr_offset(code: &[u8], wide: bool, from: u32, to: u32) -> Option<usize> {
    let (load, scale) = if wide { (0xf940_0000u32, 8) } else { (0xb940_0000u32, 4) };
    let words = code.chunks_exact(4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]));
    words.into_iter().find(|w| w & 0xffc0_03ff == load | from << 5 | to).map(|w| ((w >> 10) & 0xfff) as usize * scale)
}

/// The first `len` bytes of the function at `addr`.
///
/// # Safety
/// `addr` must be the start of a function at least `len` bytes long (code is always readable).
pub unsafe fn code(addr: usize, len: usize) -> &'static [u8] {
    std::slice::from_raw_parts(addr as *const u8, len)
}

/// The layout, from the four accessor functions' code.
///
/// # Safety
/// Each address must be the named Noesis function.
pub unsafe fn layout(text_block_get_inlines: usize, span_get_inlines: usize, collection_count: usize, collection_get: usize) -> Option<Layout> {
    if cfg!(target_arch = "aarch64") {
        return Some(Layout {
            text_block_inlines: ldr_offset(code(text_block_get_inlines, 36), true, 19, 0)?,
            span_inlines: ldr_offset(code(span_get_inlines, 36), true, 19, 0)?,
            count: ldr_offset(code(collection_count, 8), false, 0, 0)?,
            items: ldr_offset(code(collection_get, 48), true, 0, 8)?,
        });
    }
    Some(Layout {
        text_block_inlines: mov_rax_rbx_disp32(code(text_block_get_inlines, 32))?,
        span_inlines: mov_rax_rbx_disp32(code(span_get_inlines, 32))?,
        count: mov_eax_rdi_disp8(code(collection_count, 8))?,
        items: mov_rax_rsi_disp8(code(collection_get, 24))?,
    })
}

/// The items of the inline collection held in the field at `owner + field` (none when there is no collection).
///
/// # Safety
/// `owner` must be a live `TextBlock` or `Span` and `layout` this game's.
pub unsafe fn inlines(owner: usize, field: usize, layout: &Layout) -> Vec<usize> {
    let collection = *((owner + field) as *const usize);
    if collection == 0 {
        return Vec::new();
    }
    let n = (*((collection + layout.count) as *const i32)).clamp(0, 1024) as usize;
    let items = *((collection + layout.items) as *const usize);
    if items == 0 {
        return Vec::new();
    }
    (0..n).map(|i| *((items + 8 * i) as *const usize)).filter(|&p| p != 0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displacements_are_read_from_the_accessors() {
        // Noesis::TextBlock::GetInlines: push rbx; mov rbx,rdi; call ...; mov rax,[rbx+0x270]; pop rbx; ret
        let get_inlines = [0x53, 0x48, 0x89, 0xfb, 0xe8, 0xd7, 0xe8, 0x32, 0x02, 0x48, 0x8b, 0x83, 0x70, 0x02, 0x00, 0x00, 0x5b, 0xc3];
        assert_eq!(mov_rax_rbx_disp32(&get_inlines), Some(0x270));
        // Noesis::BaseCollection::Count: mov eax,[rdi+0x20]; ret
        assert_eq!(mov_eax_rdi_disp8(&[0x8b, 0x47, 0x20, 0xc3]), Some(0x20));
        // Noesis::BaseCollection::GetComponent: push rbx; mov rbx,rdi; cmp [rsi+0x20],edx; jle; mov rax,[rsi+0x18]
        let get = [0x53, 0x48, 0x89, 0xfb, 0x39, 0x56, 0x20, 0x7e, 0x1b, 0x48, 0x8b, 0x46, 0x18];
        assert_eq!(mov_rax_rsi_disp8(&get), Some(0x18));
        assert_eq!(mov_eax_rdi_disp8(&[0xc3]), None);
    }

    /// ARM64 instructions as the bytes they are in memory.
    fn arm(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    #[test]
    fn offsets_are_read_from_the_arm_accessors() {
        // Noesis::TextBlock::GetInlines: stp; stp; add; mov x19,x0; bl EnsureInlines; ldr x0,[x19,#0x270]; ldp; ldp; ret
        let get_inlines = arm(&[0xa9be4ff4, 0xa9017bfd, 0x910043fd, 0xaa0003f3, 0x94000005, 0xf9413a60, 0xa9417bfd, 0xa8c24ff4, 0xd65f03c0]);
        assert_eq!(ldr_offset(&get_inlines, true, 19, 0), Some(0x270));
        // Noesis::BaseCollection::Count: ldr w0,[x0,#0x20]; ret
        assert_eq!(ldr_offset(&arm(&[0xb9402000, 0xd65f03c0]), false, 0, 0), Some(0x20));
        // Noesis::BaseCollection::GetComponent: stp; stp; add; mov x19,x8; ldr w8,[x0,#0x20]; cmp; b.le; ldr x8,[x0,#0x18]
        let get = arm(&[0xa9be4ff4, 0xa9017bfd, 0x910043fd, 0xaa0803f3, 0xb9402008, 0x6b01011f, 0x5400016d, 0xf9400c08]);
        assert_eq!(ldr_offset(&get, true, 0, 8), Some(0x18));
        assert_eq!(ldr_offset(&get, false, 0, 8), Some(0x20), "the count, a 32-bit load");
        assert_eq!(ldr_offset(&arm(&[0xd65f03c0]), true, 0, 0), None);
    }
}
