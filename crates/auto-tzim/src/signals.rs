use auto_tzim_core::runner::{Cancellation, Interrupt};
use signal_hook::consts::{SIGINT, SIGTERM};
use signal_hook::SigId;
use std::io;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;

pub struct ApplySignals {
    pub cancellation: Cancellation,
    registrations: Vec<SigId>,
}

impl ApplySignals {
    pub fn install() -> io::Result<Self> {
        let flag = Arc::new(AtomicUsize::new(0));
        let mut signals = Self {
            cancellation: Cancellation::with_signal_flag(Arc::clone(&flag)),
            registrations: Vec::with_capacity(2),
        };
        for (signal, interrupt) in [(SIGINT, Interrupt::Int), (SIGTERM, Interrupt::Term)] {
            signals
                .registrations
                .push(signal_hook::flag::register_usize(
                    signal,
                    Arc::clone(&flag),
                    interrupt as usize,
                )?);
        }
        Ok(signals)
    }
}

impl Drop for ApplySignals {
    fn drop(&mut self) {
        for registration in self.registrations.drain(..) {
            signal_hook::low_level::unregister(registration);
        }
    }
}
