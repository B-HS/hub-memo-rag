//! Runs the server between a hub and a server for embeddings that only pretend to be some.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::{post, put},
};
use hub_memo_rag::{Config, Worker};
use serde_json::{Value, json};
use tokio::{net::TcpListener, sync::mpsc, time::timeout};

type Answers = Arc<Mutex<Vec<(StatusCode, Value)>>>;

/// What the pretended servers were asked.
struct Stage {
    worker: Worker,
    results: mpsc::UnboundedReceiver<Value>,
    embedded: Arc<Mutex<Vec<Value>>>,
}

async fn serve(router: Router) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await });
    address
}

/// Answers with a vector that tells the length of each text, and in the wrong order.
async fn embed(State((asked, failures)): State<(Arc<Mutex<Vec<Value>>>, Answers)>, Json(body): Json<Value>) -> (StatusCode, Json<Value>) {
    asked.lock().unwrap().push(body.clone());
    if let Some((status, answer)) = failures.lock().unwrap().pop() {
        return (status, Json(answer));
    }
    let texts = body["input"].as_array().unwrap();
    if texts.contains(&json!("too long")) {
        return (StatusCode::PAYLOAD_TOO_LARGE, Json(json!(null)));
    }
    let texts = texts.iter().enumerate();
    let data = texts.map(|(index, text)| {
        let mut embedding = [0; 1500];
        embedding[..2].copy_from_slice(&[text.as_str().unwrap().chars().count(), 1]);
        embedding[1024] = 9;
        json!({ "index": index, "embedding": &embedding[..] })
    });
    let data: Vec<_> = data.rev().collect();
    (StatusCode::OK, Json(json!({ "data": data })))
}

/// Starts everything. The hub gives out the work once, and then has none.
async fn stage(work: Vec<(StatusCode, Value)>, embedding_failures: Vec<(StatusCode, Value)>) -> Stage {
    let (sender, results) = mpsc::unbounded_channel();
    let work: Answers = Arc::new(Mutex::new(work.into_iter().rev().collect()));
    let give = async |State(work): State<Answers>, headers: HeaderMap, Json(body): Json<Value>| {
        assert_eq!(headers["authorization"], "Bearer hub_test");
        assert_eq!(body, json!({ "model": "test/model", "waitSeconds": 25 }));
        let next = work.lock().unwrap().pop();
        if next.is_none() {
            tokio::time::sleep(Duration::from_secs(20)).await;
        }
        let (status, data) = next.unwrap_or((StatusCode::OK, json!({})));
        (status, Json(json!({ "success": status.is_success(), "data": data })))
    };
    let take = async move |Json(body): Json<Value>| {
        sender.send(body).unwrap();
        Json(json!({ "success": true, "data": { "stored": 1, "stale": 0 } }))
    };
    let hub = Router::new()
        .route("/api/memo/rag/work", post(give))
        .with_state(work)
        .route("/api/memo/rag/results", put(take));
    let embedded = Arc::default();
    let failures: Answers = Arc::new(Mutex::new(embedding_failures));
    let embeddings = Router::new()
        .route("/v1/embeddings", post(embed))
        .with_state((Arc::clone(&embedded), failures));
    let (hub, embeddings) = (serve(hub).await, serve(embeddings).await);
    let config = Config::read(|name| {
        let value = match name {
            "HUB_URL" => &hub,
            "HUB_TOKEN" => "hub_test",
            "EMBEDDINGS_URL" => &embeddings,
            "RAG_MODEL" => "test/model",
            "EMBEDDINGS_MODEL" => "served",
            "QUESTION_PREFIX" => "q: ",
            "EMBEDDINGS_BATCH" => "2",
            _ => return None,
        };
        Some(value.to_owned())
    });
    Stage {
        worker: Worker::new(&config.unwrap()).unwrap(),
        results,
        embedded,
    }
}

impl Stage {
    /// Lets the server work until it has stored something so many times.
    async fn results(&mut self, count: usize) -> Vec<Value> {
        let results = async {
            let mut results = Vec::new();
            while results.len() < count {
                results.push(self.results.recv().await.unwrap());
            }
            results
        };
        tokio::select! {
            () = self.worker.run() => unreachable!("it never ends by itself"),
            results = timeout(Duration::from_secs(10), results) => results.expect("the hub gets its results"),
        }
    }
}

fn chunk(id: u64, text: &str) -> Value {
    json!({ "id": id, "contentHash": format!("hash-{id}"), "text": text })
}

#[tokio::test]
async fn answers_questions_before_it_indexes_memos() {
    let work = json!({
        "questions": [{ "id": "one", "text": "뭐였지" }],
        "chunks": [chunk(1, "가"), chunk(2, "나나나나나나나"), chunk(3, "가")],
    });
    let mut stage = stage(vec![(StatusCode::OK, work)], Vec::new()).await;
    let results = stage.results(2).await;
    // [6, 1, 0, ...], shortened to a length of one. The rest is not sent.
    let vector = format!("fRUA{}AA==", "A".repeat(1360));
    assert_eq!(
        results[0],
        json!({ "model": "test/model", "questions": [{ "id": "one", "vector": vector }] })
    );
    let chunks = results[1]["chunks"].as_array().unwrap();
    assert!(results[1].get("questions").is_none());
    let ids: Vec<_> = chunks
        .iter()
        .map(|chunk| (chunk["id"].as_u64().unwrap(), chunk["contentHash"].as_str().unwrap()))
        .collect();
    assert_eq!(ids, [(1, "hash-1"), (2, "hash-2"), (3, "hash-3")]);
    assert_eq!(chunks[0]["vector"], chunks[2]["vector"]);
    assert_ne!(
        chunks[0]["vector"], chunks[1]["vector"],
        "every text gets its own, whatever the order of the answer"
    );

    let embedded = stage.embedded.lock().unwrap();
    assert_eq!(embedded[0], json!({ "model": "served", "input": ["q: 뭐였지"] }));
    assert_eq!(
        embedded[1]["input"],
        json!(["가", "나나나나나나나"]),
        "not more at once than the server takes"
    );
    assert_eq!(embedded[2]["input"], json!(["가"]));
}

#[tokio::test]
async fn goes_on_after_failures() {
    let work = json!({ "chunks": [chunk(1, "가")] });
    let answers = vec![
        (StatusCode::BAD_GATEWAY, json!(null)),
        (StatusCode::OK, work.clone()),
        (StatusCode::OK, work),
    ];
    // Too few vectors, which would end up with the wrong memos.
    let failures = vec![(StatusCode::OK, json!({ "data": [] }))];
    let mut stage = stage(answers, failures).await;
    assert_eq!(stage.results(1).await[0]["chunks"][0]["id"], 1);
}

#[tokio::test]
async fn leaves_out_what_the_model_cannot_take() {
    let work = json!({ "chunks": [chunk(1, "가"), chunk(2, "too long"), chunk(3, "나")] });
    let mut stage = stage(vec![(StatusCode::OK, work)], Vec::new()).await;
    let results = stage.results(1).await.remove(0);
    let ids: Vec<_> = results["chunks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|chunk| chunk["id"].as_u64().unwrap())
        .collect();
    assert_eq!(ids, [1, 3]);
    assert_eq!(results["failed"], json!([{ "id": 2, "contentHash": "hash-2" }]));
}
