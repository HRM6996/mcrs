use std::time::Duration;

use serde_json::Value;
use serde_json::json;

use crate::support::Sandbox;
use crate::support::fake_workdir;
use crate::support::gone_within;

#[test]
fn two_servers_start_answer_and_stop() {
    let sandbox = Sandbox::new("lifecycle");
    let started: Vec<Value> = (0..2)
        .map(|_| {
            let text = sandbox.ok("server_start", &json!({ "workdir": fake_workdir() }));
            serde_json::from_str(&text).unwrap()
        })
        .collect();
    assert_ne!(started[0]["port"], started[1]["port"]);
    assert_ne!(started[0]["id"], started[1]["id"]);
    let id = started[0]["id"].as_str().unwrap();

    let ready = sandbox.ok(
        "wait",
        &json!({ "id": id, "until": "server_ready", "timeout_s": 10 }),
    );
    assert!(ready.contains("entering Playing state"), "{ready}");

    let tail = sandbox.ok("logs", &json!({ "id": id }));
    assert_eq!(tail.lines().count(), 50, "{tail}");
    assert!(tail.ends_with("entering Playing state\n"), "{tail}");

    let errors = sandbox.ok("logs", &json!({ "id": id, "level": "error" }));
    let port = started[0]["port"].to_string();
    assert_eq!(
        errors.trim(),
        format!("ERROR something broke on port {port}")
    );

    let replies = sandbox.ok(
        "command",
        &json!({ "id": id, "commands": ["say hi", "list"] }),
    );
    let replies: Value = serde_json::from_str(&replies).unwrap();
    assert_eq!(replies[0]["reply"], json!(["say hi"]));
    assert_eq!(replies[1]["reply"], json!(["list"]));

    let timeout = sandbox.run(
        None,
        "wait",
        &json!({ "id": id, "until": "entering Playing state", "timeout_s": 1 }),
    );
    assert!(!timeout.status.success());
    let message = String::from_utf8_lossy(&timeout.stderr);
    assert!(message.starts_with("timeout"), "{message}");
    assert!(message.contains("entering Playing state"), "{message}");

    let stopped = sandbox.ok("stop", &json!({ "id": "all" }));
    assert_eq!(stopped.lines().count(), 2, "{stopped}");
    for server in &started {
        let pid = server["pid"].as_u64().unwrap();
        assert!(
            gone_within(pid, Duration::from_secs(1)),
            "{pid} survived stop"
        );
    }
}

#[test]
fn client_state_and_wait_report_an_exited_client() {
    use std::os::unix::fs::PermissionsExt;

    let sandbox = Sandbox::new("exited_client");
    let workdir = sandbox.state.join("workdir");
    let bin = workdir.join("target/release");
    std::fs::create_dir_all(&bin).unwrap();
    let fake_mcrs = std::path::PathBuf::from(fake_workdir()).join("target/release/mcrs");
    std::fs::copy(fake_mcrs, bin.join("mcrs")).unwrap();
    let client_bin = bin.join("mcrs_minecraft_client");
    std::fs::write(
        &client_bin,
        "#!/bin/sh\necho 'Quitting the application due to Validation RenderError' >&2\nexit 1\n",
    )
    .unwrap();
    let mut perms = std::fs::metadata(&client_bin).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&client_bin, perms).unwrap();

    let server: Value = serde_json::from_str(&sandbox.ok(
        "server_start",
        &json!({ "workdir": workdir.display().to_string() }),
    ))
    .unwrap();
    let server_id = server["id"].as_str().unwrap();
    sandbox.ok(
        "wait",
        &json!({ "id": server_id, "until": "server_ready", "timeout_s": 10 }),
    );
    let client: Value = serde_json::from_str(&sandbox.ok(
        "client_start",
        &json!({ "workdir": workdir.display().to_string(), "server": server_id }),
    ))
    .unwrap();
    let client_id = client["id"].as_str().unwrap();
    let client_pid = client["pid"].as_u64().unwrap();
    assert!(gone_within(client_pid, Duration::from_secs(5)));

    for (tool, args) in [
        ("client_state", json!({ "id": client_id, "query": "ready" })),
        (
            "wait",
            json!({ "id": client_id, "until": "world_ready", "timeout_s": 10 }),
        ),
    ] {
        let output = sandbox.run(None, tool, &args);
        assert!(!output.status.success(), "{tool} succeeded");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("exited"), "{tool}: {stderr}");
        assert!(
            stderr.contains("Validation RenderError"),
            "{tool}: {stderr}"
        );
    }

    sandbox.ok("stop", &json!({ "id": server_id }));
}
