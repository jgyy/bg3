//! Text a `TextBlock` shows through inlines (runs of formatted text) rather than its `Text` property: the game's
//! dialog answers, among others.
//!
//! The inlines are read without calling anything that could change the element: the inline collection is a field
//! of the `TextBlock` (and of a `Span`), and a collection keeps its items in an array with a count. The offsets of
//! those fields are read from the game's own accessor functions when the bridge starts (`GetInlines` ends in
//! `mov rax, [rbx + disp32]`, `BaseCollection::Count` is `mov eax, [rdi + disp8]`, `GetComponent` loads the array
//! with `mov rax, [rsi + disp8]`), so a game update that moves them is followed.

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
}
