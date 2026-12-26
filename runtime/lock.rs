// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

use core::sync::atomic::{AtomicBool, Ordering};

// Only for a few instructions: a thread that waits does not sleep
pub struct Lock {
    is_locked: AtomicBool,
}

impl Lock {
    pub const fn new() -> Lock {
        Lock {
            is_locked: AtomicBool::new(false),
        }
    }

    pub fn lock(&self) {
        while self.is_locked.swap(true, Ordering::Acquire) {
            core::hint::spin_loop();
        }
    }

    pub fn unlock(&self) {
        self.is_locked.store(false, Ordering::Release);
    }
}
