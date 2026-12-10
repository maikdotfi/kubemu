//! The helper against the real `kubemu` binary (`kubemu up --executor sim`):
//! save, fork, a FaultSchedule that fails the fork's lists, its fault log,
//! down. Needs `target/<profile>/kubemu`, which `cargo test --workspace`
//! builds; `cargo test -p kubemu-helper` alone needs `cargo build -p
//! kubemu-cli` first.

use std::path::PathBuf;

use kubemu_helper::Kubemu;

fn binary() -> PathBuf {
    // The nearest directory above this test executable that holds kubemu:
    // target/<profile>, however deep Cargo puts its tests.
    let exe = std::env::current_exe().expect("test executable");
    exe.ancestors()
        .skip(1)
        .map(|d| d.join("kubemu"))
        .find(|b| b.is_file())
        .unwrap_or_else(|| {
            panic!(
                "no kubemu above {}: run `cargo build -p kubemu-cli`",
                exe.display()
            )
        })
}

#[test]
fn fork_fault_log_and_down() {
    let dir = kubemu_env_real::fs::temp_dir().join(format!("kubemu-helper-{}", std::process::id()));
    kubemu_env_real::fs::create_dir_all(&dir).unwrap();
    let state = dir.join("state");
    let k = Kubemu::up(
        &binary(),
        &dir,
        &[
            "--executor",
            "sim",
            "--cluster",
            "base",
            "--state-dir",
            &state.to_string_lossy(),
        ],
    )
    .unwrap();
    assert_eq!(k.started().unwrap().name, "base");

    k.save("snap", "base").unwrap();
    let fork = k.fork("snap", "lists-fail").unwrap();
    assert!(fork.kubeconfig.exists());
    k.apply_faults(
        "lists-fail",
        "apiVersion: kubemu.dev/v1alpha1\nkind: FaultSchedule\nseed: 3\ngenerators:\n  - {fault: api-error, status: 503, target: {verbs: [list], resources: [configmaps]}}\n",
    )
    .unwrap();

    // The fork's server, from its kubeconfig; plain HTTP shares the port.
    let kc = String::from_utf8(kubemu_env_real::fs::read(&fork.kubeconfig).unwrap()).unwrap();
    let addr = kc
        .split("server: https://")
        .nth(1)
        .unwrap()
        .lines()
        .next()
        .unwrap();
    let list = |path| kubemu_env_real::net::http_get(addr, path).unwrap().0;
    assert_eq!(list("/api/v1/namespaces/default/configmaps"), 503);
    assert_eq!(
        list("/api/v1/namespaces/default/secrets"),
        200,
        "not targeted"
    );
    // The base cluster has no schedule.
    let base = k.faults("base").unwrap();
    assert!(base.0.is_empty(), "{base:?}");

    let (faults, jsonl) = k.faults("lists-fail").unwrap();
    assert_eq!(faults.len(), 1, "{jsonl}");
    assert_eq!(faults[0].point, "api");
    assert_eq!(faults[0].fault, "api-error status=503");
    assert_eq!(faults[0].n, 0);
    assert!(
        faults[0].target.starts_with("list configmaps default/"),
        "{:?}",
        faults[0]
    );

    k.clear_faults("lists-fail").unwrap();
    assert_eq!(list("/api/v1/namespaces/default/configmaps"), 200);
    k.down("lists-fail").unwrap();
    let err = k.down("lists-fail").unwrap_err();
    assert!(err.0.contains("down --cluster lists-fail"), "{err}");
    drop(k);
    let _ = kubemu_env_real::fs::remove_dir_all(&dir);
}
