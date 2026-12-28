//! What the bridge does the Linux way: the game's executable is an ELF file whose symbol table is read from
//! `/proc/self/exe` ([`elf`]), and its window and input are SDL's ([`sdl`]). The hooks themselves need nothing here:
//! the library is preloaded (`LD_PRELOAD`), so each function it defines under the C library's or SDL's name is the
//! one the game binds to.

pub mod elf;
pub mod purse;
pub mod sdl;
