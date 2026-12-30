//! A port of its own for each temporary project whose review page listens. The product takes one from 47000 to 47999, by the path and free
//! within one library only, so two libraries can meet on one, or on the operator's own listener.

use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

const FIRST: u32 = 20_000;
const MANY: u32 = 20_000;

/// Write the keys file of the project `id` before the product makes one.
pub fn own(library: &Path, id: &str) {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let port = loop {
        let port = (FIRST + (std::process::id().wrapping_mul(97) + NEXT.fetch_add(1, Ordering::Relaxed)) % MANY) as u16;
        if std::net::TcpListener::bind(("127.0.0.1", port)).is_ok() {
            break port;
        }
    };
    let keys = library.join(format!(".local/reviews/{id}.json"));
    std::fs::create_dir_all(keys.parent().unwrap()).unwrap();
    std::fs::write(keys, format!("{{\"port\": {port}, \"key\": \"{:032x}\"}}", u128::from(port) << 64 | u128::from(std::process::id()))).unwrap();
}
