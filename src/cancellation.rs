use std::io::{self, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{RwLock, RwLockReadGuard};

static CANCELLED: AtomicBool = AtomicBool::new(false);
static PUBLICATION: RwLock<()> = RwLock::new(());

pub fn listen() -> io::Result<()> {
    std::thread::Builder::new()
        .name("compiler cancellation".into())
        .spawn(|| {
            // Studio keeps the write end open until Cancel is pressed.
            if io::stdin().read(&mut [0]).is_ok() {
                CANCELLED.store(true, Ordering::Relaxed);
                let _guard = PUBLICATION
                    .write()
                    .unwrap_or_else(|error| error.into_inner());
                std::process::exit(1);
            }
        })?;
    Ok(())
}

pub(crate) fn check() -> io::Result<()> {
    if CANCELLED.load(Ordering::Relaxed) {
        Err(io::ErrorKind::Interrupted.into())
    } else {
        Ok(())
    }
}

// Keep the cancellation listener out of transactions on live files.
pub(crate) fn protect_publication() -> RwLockReadGuard<'static, ()> {
    PUBLICATION
        .read()
        .unwrap_or_else(|error| error.into_inner())
}
