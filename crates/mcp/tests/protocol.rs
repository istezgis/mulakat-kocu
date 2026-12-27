//! Sunucuyla, gerçek bir istemci gibi JSON satırlarıyla konuşur.

use coach_core::Coach;
use coach_core::store::Store;
use coach_mcp::CoachServer;
use rmcp::ServiceExt;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, ReadHalf, WriteHalf};

struct Client {
    lines: tokio::io::Lines<BufReader<ReadHalf<DuplexStream>>>,
    out: WriteHalf<DuplexStream>,
    id: u32,
}

impl Client {
    async fn send(&mut self, message: Value) {
        self.out.write_all(format!("{message}\n").as_bytes()).await.unwrap();
    }

    async fn call(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        self.send(json!({"jsonrpc": "2.0", "id": self.id, "method": method, "params": params})).await;
        serde_json::from_str(&self.lines.next_line().await.unwrap().unwrap()).unwrap()
    }

    async fn tool(&mut self, name: &str, arguments: Value) -> (bool, String) {
        let reply = self.call("tools/call", json!({"name": name, "arguments": arguments})).await;
        let result = &reply["result"];
        (result["isError"] == true, result["content"][0]["text"].as_str().unwrap().to_string())
    }
}

async fn connect() -> Client {
    let (ours, theirs) = tokio::io::duplex(1 << 20);
    tokio::spawn(async move {
        let server = CoachServer::new(Coach::new(Store::in_memory().unwrap()).unwrap());
        server.serve(tokio::io::split(theirs)).await.unwrap().waiting().await.unwrap();
    });
    let (read, out) = tokio::io::split(ours);
    let mut client = Client { lines: BufReader::new(read).lines(), out, id: 0 };
    client
        .call(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}}),
        )
        .await;
    client.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).await;
    client
}

fn question(topic: &str) -> Value {
    json!({
        "topic": topic, "q": "Soru?", "answer": "a", "explain": "e", "mentor": "m", "author": "Claude",
        "wrong": [{"text": "b", "why": "y"}, {"text": "c", "why": "y"}]
    })
}

#[tokio::test(flavor = "current_thread")]
async fn tools_are_listed_with_descriptions() {
    let mut client = connect().await;
    let reply = client.call("tools/list", json!({})).await;
    let tools = reply["result"]["tools"].as_array().unwrap();
    let mut names: Vec<_> = tools.iter().map(|tool| tool["name"].as_str().unwrap()).collect();
    names.sort_unstable();
    assert_eq!(names, ["add_question", "get_brief", "get_overview"]);
    assert!(tools.iter().all(|tool| tool["description"].as_str().unwrap().len() > 40));
}

#[tokio::test(flavor = "current_thread")]
async fn an_added_question_is_visible_and_a_bad_one_is_explained() {
    let mut client = connect().await;
    let (failed, message) = client.tool("add_question", question("cobol")).await;
    assert!(failed && message.contains("bilinmeyen konu"), "{message}");

    assert!(!client.tool("add_question", question("sql")).await.0);
    let (_, overview) = client.tool("get_overview", json!({})).await;
    let overview: Value = serde_json::from_str(&overview).unwrap();
    let sql = overview["topics"].as_array().unwrap().iter().find(|topic| topic["id"] == "sql").unwrap();
    assert_eq!(sql["total"], 7);

    let (failed, brief) = client.tool("get_brief", json!({})).await;
    assert!(!failed && brief.contains("existing"));
}
