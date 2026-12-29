//! The title's ped cut-out programs with our code in them, each made once.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use crate::nylon;

/// Programs with our code, and those left as they are.
pub static PATCHED: AtomicU32 = AtomicU32::new(0);
pub static REFUSED: AtomicU32 = AtomicU32::new(0);

type Done = HashMap<[u8; 32], Option<Arc<Vec<u8>>>>;
static DONE: Mutex<Option<Done>> = Mutex::new(None);

/// Mesh programs with our code, and those left as they are.
pub static MESHES: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

/// The container of the mesh program that goes with a pixel program of ours.
pub fn ours_mesh(container: &[u8]) -> Option<Arc<Vec<u8>>> {
    let hash = blake3::hash(container);
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    let done = done.get_or_insert_with(HashMap::new);
    if let Some(known) = done.get(hash.as_bytes()) {
        return known.clone();
    }
    done.insert(*hash.as_bytes(), None);
    let new = match nylon::patched_mesh(container) {
        Ok(new) => Arc::new(new),
        Err(e) => {
            MESHES[1].fetch_add(1, Relaxed);
            let name = nylon::entry_name(container).unwrap_or("?");
            crate::say!("program {} {name}: left as it is ({e}): no skin fix there", &hash.to_hex()[..16]);
            return None;
        }
    };
    MESHES[0].fetch_add(1, Relaxed);
    done.insert(*hash.as_bytes(), Some(new.clone()));
    Some(new)
}

/// The container to hand over in place of `container`; none: the title's own.
///
/// The title names each program in thousands of pipelines, so a new container
/// is kept for the run. (The runner copies it inside the call and translates
/// its own copy later on: nothing of ours has to outlive the call.)
pub fn ours(container: &[u8]) -> Option<Arc<Vec<u8>>> {
    if !nylon::may_be_ours(container) {
        return None;
    }
    let hash = blake3::hash(container);
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    let done = done.get_or_insert_with(HashMap::new);
    if let Some(known) = done.get(hash.as_bytes()) {
        return known.clone();
    }
    // (Entered ahead of the work: a panic in it leaves the title's own for good.)
    done.insert(*hash.as_bytes(), None);
    let short = &hash.to_hex()[..16];
    let name = nylon::entry_name(container).unwrap_or("?");
    let new = match nylon::patched(container)? {
        Ok(new) => {
            PATCHED.fetch_add(1, Relaxed);
            crate::say!("program {short} {name}: our code is in");
            Arc::new(new)
        }
        Err(e) => {
            REFUSED.fetch_add(1, Relaxed);
            crate::say!("program {short} {name}: left as it is ({e})");
            return None;
        }
    };
    done.insert(*hash.as_bytes(), Some(new.clone()));
    Some(new)
}
