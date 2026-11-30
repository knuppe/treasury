//! The first vaults opened in a process, from several threads at once.
//!
//! SQLite marks itself initialised before it runs SQLCipher's own initialisation
//! (`SQLITE_EXTRA_INIT`), outside its init mutex. A thread that opened a connection in that window
//! used to fail `PRAGMA key` with "sqlcipher not initialized", reported as "PRAGMA key requires a
//! key of one or more characters". This test runs in its own process, so its threads are the
//! first SQLite users, as the first tests of the core's unit test binary are.

use std::sync::{Arc, Barrier};

use treasury_core::storage::Db;
use treasury_core::vault::KdfParams;

const THREADS: usize = 16;

/// The cheapest Argon2 parameters: the test is about opening, not about the key derivation.
const KDF: KdfParams = KdfParams {
    version: 0,
    m_kib: 64,
    t_cost: 1,
    p_cost: 1,
};

#[test]
fn the_first_vaults_open_together() {
    let dir = tempfile::tempdir().unwrap();
    let start = Arc::new(Barrier::new(THREADS));
    let threads: Vec<_> = (0..THREADS)
        .map(|i| {
            let path = dir.path().join(format!("v{i}.db"));
            let start = Arc::clone(&start);
            std::thread::spawn(move || {
                start.wait();
                Db::create(&path, "s", KDF)
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            })
        })
        .collect();
    for (i, t) in threads.into_iter().enumerate() {
        t.join()
            .unwrap()
            .unwrap_or_else(|e| panic!("vault {i}: {e}"));
    }
}
