//! `export_job` and the attached files of a job over MCP (hunt 2026-12-31).

use std::path::PathBuf;
use std::sync::Barrier;

use serde_json::json;
use tectora_core::store::Store;

use super::session::server;
use crate::Server;

/// LIB-02: two AI clients that export two jobs under one name at the same
/// moment were told the same path, and one job was gone from it.
#[test]
fn two_clients_exporting_under_one_name_get_a_file_each() {
    const N: usize = 4;
    let first = server();
    let dir = first.store.dir.clone();
    let ids: Vec<String> = (0..N)
        .map(|n| {
            let mut p = tectora_core::examples::find("gable").unwrap().project();
            p.name = format!("Job {n}");
            first.store.save(None, &p).unwrap()
        })
        .collect();
    for round in 0..8 {
        let barrier = Barrier::new(N);
        let mut paths: Vec<PathBuf> = std::thread::scope(|s| {
            let clients: Vec<_> = (ids.iter())
                .map(|id| {
                    let (dir, barrier) = (dir.clone(), &barrier);
                    s.spawn(move || {
                        let mut client = Server::new(Store::new(dir).unwrap());
                        let args = json!({ "id": id, "name": format!("offer {round}"), "summary": "For the customer" });
                        barrier.wait();
                        let r = client.call_tool("export_job", &args).unwrap();
                        PathBuf::from(r["path"].as_str().unwrap())
                    })
                })
                .collect();
            clients.into_iter().map(|c| c.join().unwrap()).collect()
        });
        for (n, path) in paths.iter().enumerate() {
            let other = server();
            let id = tectora_core::bundle::import(&other.store, path).unwrap();
            let held = other.store.load(&id).unwrap().name;
            assert_eq!(held, format!("Job {n}"), "{}", path.display());
            let _ = std::fs::remove_dir_all(&other.store.dir);
        }
        paths.sort();
        paths.dedup();
        assert_eq!(paths.len(), N, "round {round}: {paths:?}");
    }
    let _ = std::fs::remove_dir_all(dir);
}
