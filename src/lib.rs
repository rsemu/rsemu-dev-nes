//! The console's own I/O: the controller ports and OAM DMA.
//!
//! Everything on the NES motherboard that is neither the CPU, the PPU, the APU
//! nor the cartridge. It is a short list, because there is very little else:
//!
//! | Module | Class | Decodes |
//! | --- | --- | --- |
//! | [`input`] | `nes.ports` | `$4016`/`$4017` — the two controller ports |
//! | [`dma`] | `nes.oamdma` | `$4014` — the sprite DMA unit |
//!
//! Both sit inside the RP2A03 package alongside the CPU and the APU, but
//! neither is part of either: `$4016` is a latch and two shift registers driven
//! straight off the connector pins, and `$4014` is a small state machine that
//! borrows the bus. Modelling them as their own devices is what lets a machine
//! description map exactly the bytes each one decodes — see
//! [`crate::dev::apu::WINDOWS`], which leaves precisely those holes.
//!
//! Source: the NESdev wiki, [Standard
//! controller](https://www.nesdev.org/wiki/Standard_controller),
//! [Controller port registers](https://www.nesdev.org/wiki/Controller_port_registers),
//! [Input devices](https://www.nesdev.org/wiki/Input_devices) and
//! [DMA](https://www.nesdev.org/wiki/DMA). Clean-room throughout: no emulator
//! source was consulted for either.
//!
//! # `no_std`
//!
//! `no_std + alloc`, no dependencies, no `unsafe`.

#![cfg(feature = "dev-nes")]
#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]

extern crate alloc;

/// Package version of this crate, for recording the build alongside a snapshot.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

// Path-preserving imports (rsemu docs/split/design.md §1.1). The code here
// moved out of the rsemu monolith and still names `crate::core::…`,
// `crate::dev::…` and so on; these resolve those paths to the crates that
// hold them now. Transitional: the paths can be rewritten to the direct form
// at leisure.
#[allow(unused_imports)]
use rsemu_core as core;
#[allow(unused_imports)]
use rsemu_core::host;
#[allow(unused_imports)]
use rsemu_core::machine;
#[allow(unused_imports)]
pub(crate) mod cpu {
    #[cfg(feature = "rsemu-cpu-mos6502")]
    pub(crate) use rsemu_cpu_mos6502 as mos6502;
}
#[allow(unused_imports)]
pub(crate) mod dev {
    pub(crate) use crate as nes;
    #[cfg(feature = "dev-nes")]
    pub(crate) use crate::apu;
    #[cfg(feature = "dev-nes")]
    pub(crate) use crate::cart;
    #[cfg(feature = "dev-nes")]
    pub(crate) use crate::ppu;
    pub(crate) use rsemu_core::dev::*;
    pub(crate) use rsemu_core::dt::fdt;
}

#[cfg(feature = "dev-nes")]
#[cfg_attr(docsrs, doc(cfg(feature = "dev-nes")))]
pub mod ppu;

#[cfg(feature = "dev-nes")]
#[cfg_attr(docsrs, doc(cfg(feature = "dev-nes")))]
pub mod apu;

#[cfg(feature = "dev-nes")]
#[cfg_attr(docsrs, doc(cfg(feature = "dev-nes")))]
pub mod cart;

pub mod dma;
pub mod input;

pub use dma::{OAM_DMA_CLASS, OamDma};
pub use input::{DEFAULT_PAD_PORT, NesPorts, PORTS_CLASS, Pad, buttons, pads};

use crate::core::error::Result;

pub mod machines;

/// Register the NES family (the console's I/O, the PPU, the APU and the
/// cartridges) with a
/// [`Catalog`](crate::machine::Catalog), under the family key `dev-nes`: its
/// classes, bindings, schemas and snapshot migrations (`docs/split/design.md`
/// §2.1). A second call is a no-op.
///
/// # Errors
///
/// If another family already claimed one of the classes or migration steps.
pub fn register(c: &mut crate::machine::Catalog) -> crate::core::Result<()> {
    c.versioned_family("dev-nes", crate::VERSION, |c| {
        c.add_classes(
            crate::dev::cart::nrom::register,
            crate::dev::cart::nrom::bind,
            [crate::dev::cart::nrom::schema()],
        )?;
        c.add_classes(register_classes, bind, schemas())?;
        c.add_classes(
            crate::dev::ppu::register,
            crate::dev::ppu::bind,
            [crate::dev::ppu::schema()],
        )?;
        c.add_classes(
            crate::dev::apu::register,
            crate::dev::apu::bind,
            [crate::dev::apu::schema()],
        )?;
        crate::dev::apu::migrations(c.migrations_mut())?;
        crate::dev::ppu::migrations(c.migrations_mut())?;
        c.add_pad_hook(input::pads::HOOK);
        c.add_display_hook(crate::dev::ppu::display::HOOK);
        c.add_audio_hook(crate::dev::apu::audio::HOOK);
        machines::register(c)?;
        Ok(())
    })
}

/// Add every class in this module to a registry.
///
/// Registration is explicit per feature rather than link-time magic
/// (`ROADMAP.md` §4.4); one call per module keeps
/// [`catalog`](crate::machine::catalog) to a line.
///
/// # Errors
///
/// [`crate::core::Error::Config`] if a class name is already taken.
pub fn register_classes(registry: &mut crate::core::Registry) -> Result<()> {
    input::register(registry)?;
    dma::register(registry)
}

/// Bind every class in this module into the machine graph.
///
/// # Errors
///
/// [`crate::core::Error::Config`] if a class name is already bound.
pub fn bind(bindings: &mut crate::machine::Bindings) -> Result<()> {
    input::bind(bindings)?;
    dma::bind(bindings)
}

/// What the validator should know about this module's classes.
#[must_use]
pub fn schemas() -> [crate::machine::validate::ClassSchema; 2] {
    [input::schema(), dma::schema()]
}
