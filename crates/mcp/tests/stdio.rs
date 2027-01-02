use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{Receiver, channel},
    thread,
    time::Duration,
};

use serde_json::{Value, json};

struct Client {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    next_id: u64,
}

impl Client {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_sany-mcp"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (sender, lines) = channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        let mut client = Self {
            child,
            stdin,
            lines,
            next_id: 0,
        };
        let init = client.request(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "stdio-test", "version": "0" }
            }),
        );
        assert!(
            init["result"]["capabilities"]["tools"].is_object(),
            "{init}"
        );
        client.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        client
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.stdin, "{message}").unwrap();
        self.stdin.flush().unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        loop {
            let line = self
                .lines
                .recv_timeout(Duration::from_secs(20))
                .expect("the server answers within 20 seconds");
            let message: Value = serde_json::from_str(&line).unwrap();
            if message["id"] == id {
                return message;
            }
        }
    }

    fn call(&mut self, tool: &str, arguments: Value) -> (bool, Value) {
        let response = self.request(
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        );
        let result = &response["result"];
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("{response}"));
        (
            result["isError"].as_bool().unwrap_or(false),
            serde_json::from_str(text).unwrap(),
        )
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sany-mcp-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn lists_the_five_tools_with_the_config_schema() {
    let mut client = Client::start();
    let listed = client.request("tools/list", json!({}));
    let tools = listed["result"]["tools"].as_array().unwrap();
    let mut names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    names.sort();
    assert_eq!(
        names,
        [
            "generate_project",
            "get_template",
            "list_frameworks",
            "list_languages",
            "validate_config"
        ]
    );
    let validate = tools
        .iter()
        .find(|t| t["name"] == "validate_config")
        .unwrap();
    let schema = validate["inputSchema"].to_string();
    assert!(
        schema.contains("project_name") && schema.contains("delivery"),
        "{schema}"
    );
}

#[test]
fn options_follow_the_partial_config() {
    let mut client = Client::start();
    let (_, languages) = client.call("list_languages", json!({}));
    let values: Vec<&str> = languages["choices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["value"].as_str().unwrap())
        .collect();
    assert_eq!(values, ["go", "java", "rust", "typescript"]);
    let (_, frameworks) = client.call(
        "list_frameworks",
        json!({ "config": { "stack": { "language": "go" } } }),
    );
    let supported: Vec<&str> = frameworks["choices"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["status"] == "supported")
        .map(|c| c["value"].as_str().unwrap())
        .collect();
    assert_eq!(supported, ["echo", "gin"]);
}

#[test]
fn a_bad_config_gets_field_level_issues() {
    let mut client = Client::start();
    let (is_error, typo) = client.call(
        "validate_config",
        json!({ "config": { "project_nam": "x" } }),
    );
    assert!(!is_error);
    assert_eq!(typo["ok"], false);
    assert_eq!(typo["issues"][0]["code"], "unknown_field");
    assert!(
        typo["issues"][0]["allowed"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "project_name")
    );

    let (_, planned) = client.call(
        "validate_config",
        json!({ "config": { "project_name": "my-api", "stack": { "language": "typescript" } } }),
    );
    assert_eq!(planned["issues"][0]["field"], "stack.language");
    assert_eq!(planned["issues"][0]["code"], "not_supported_yet");

    let (_, compose) = client.call(
        "validate_config",
        json!({ "config": { "project_name": "my-api", "delivery": ["compose"] } }),
    );
    assert_eq!(compose["issues"][0]["code"], "unsupported_combination");

    let (_, good) = client.call(
        "validate_config",
        json!({ "config": { "project_name": "my-api" } }),
    );
    assert_eq!(good["ok"], true);
    assert_eq!(good["combination"], "rust-axum-postgres-sqlx-clean-minimal");
}

#[test]
fn get_template_shows_the_resolved_config_and_files() {
    let mut client = Client::start();
    let (_, shown) = client.call(
        "get_template",
        json!({ "config": { "project_name": "my-api", "stack": { "language": "go" }, "delivery": ["docker"] } }),
    );
    assert_eq!(shown["template"], "go/gin");
    assert_eq!(shown["config"]["example"], "minimal");
    let files: Vec<&str> = shown["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f.as_str().unwrap())
        .collect();
    assert!(
        files.contains(&"Dockerfile") && files.contains(&"sany.yaml"),
        "{files:?}"
    );
}

#[test]
fn generate_project_writes_once_and_never_overwrites() {
    let mut client = Client::start();
    let dir = scratch("generate");
    let arguments = json!({ "config": { "project_name": "my-api" }, "dir": dir.to_str().unwrap() });

    let (is_error, made) = client.call("generate_project", arguments.clone());
    assert!(!is_error, "{made}");
    let target = dir.join("my-api");
    assert_eq!(made["path"], target.to_str().unwrap());
    assert!(target.join("Cargo.toml").is_file());
    assert!(
        fs::read_to_string(target.join("sany.yaml"))
            .unwrap()
            .starts_with("# template: rust/axum@")
    );

    fs::write(target.join("mine.txt"), "keep").unwrap();
    let (is_error, again) = client.call("generate_project", arguments);
    assert!(is_error);
    assert_eq!(again["issues"][0]["code"], "io");
    assert_eq!(fs::read_to_string(target.join("mine.txt")).unwrap(), "keep");

    let (is_error, relative) = client.call(
        "generate_project",
        json!({ "config": { "project_name": "my-api" }, "dir": "relative/path" }),
    );
    assert!(is_error);
    assert!(
        relative["issues"][0]["message"]
            .as_str()
            .unwrap()
            .contains("absolute")
    );

    let (is_error, invalid) = client.call(
        "generate_project",
        json!({ "config": { "project_name": "Bad_Name" }, "dir": dir.to_str().unwrap() }),
    );
    assert!(is_error);
    assert_eq!(invalid["issues"][0]["field"], "project_name");
    assert!(!dir.join("Bad_Name").exists());
    fs::remove_dir_all(&dir).unwrap();
}
