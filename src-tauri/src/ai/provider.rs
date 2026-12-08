//! The one boundary to a model: any OpenAI-compatible chat completions endpoint.
//! Same shape as franziska-studio's provider, without tool calls.

use crate::error::{AppError, Result};
use futures_util::StreamExt;
use serde_json::{Value, json};
use std::future::Future;
use std::pin::Pin;
use tokio_util::sync::CancellationToken;

pub type TextSink<'a> = &'a mut (dyn FnMut(&str) + Send);
pub type ChatFuture<'a> = Pin<Box<dyn Future<Output = Result<String>> + Send + 'a>>;

pub trait ChatProvider: Send + Sync {
    /// Streams one model response; text arrives through `on_text` and is returned whole at the end.
    fn stream<'a>(
        &'a self,
        messages: Vec<Value>,
        on_text: TextSink<'a>,
        cancel: CancellationToken,
    ) -> ChatFuture<'a>;
}

pub fn system(text: &str) -> Value {
    json!({ "role": "system", "content": text })
}

pub fn user(text: &str) -> Value {
    json!({ "role": "user", "content": text })
}

pub fn assistant(text: &str) -> Value {
    json!({ "role": "assistant", "content": text })
}

/// One response without interest in the stream.
pub async fn complete(
    provider: &dyn ChatProvider,
    messages: Vec<Value>,
    cancel: &CancellationToken,
) -> Result<String> {
    let mut sink = |_: &str| {};
    provider.stream(messages, &mut sink, cancel.clone()).await
}

pub struct OpenAiCompatible {
    base_url: String,
    model: String,
    api_key: Option<String>,
    client: reqwest::Client,
}

/// Accepts a base address with or without a trailing `/v1`.
pub fn api_root(base_url: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.ends_with("/v1") {
        trimmed.to_string()
    } else {
        format!("{trimmed}/v1")
    }
}

impl OpenAiCompatible {
    pub fn new(base_url: &str, model: &str, api_key: Option<String>) -> Self {
        OpenAiCompatible {
            base_url: api_root(base_url),
            model: model.to_string(),
            api_key: api_key.filter(|k| !k.is_empty()),
            client: reqwest::Client::builder()
                .connect_timeout(std::time::Duration::from_secs(10))
                .read_timeout(std::time::Duration::from_secs(180))
                .build()
                .unwrap_or_default(),
        }
    }

    fn authorized(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.api_key {
            Some(key) => request.bearer_auth(key),
            None => request,
        }
    }

    /// Lists the models the endpoint offers; used to test a connection.
    pub async fn models(&self) -> Result<Vec<String>> {
        let response = self
            .authorized(self.client.get(format!("{}/models", self.base_url)))
            .timeout(std::time::Duration::from_secs(15))
            .send()
            .await
            .map_err(|e| AppError::ai(describe(&e)))?;
        let status = response.status();
        let body: Value = response.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            return Err(AppError::ai(rejection(status.as_u16(), &body)));
        }
        let mut models: Vec<String> = body["data"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|m| m["id"].as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        models.sort();
        Ok(models)
    }

    async fn run(&self, messages: Vec<Value>, on_text: TextSink<'_>) -> Result<String> {
        let body = json!({ "model": self.model, "stream": true, "messages": messages });
        let response = self
            .authorized(
                self.client
                    .post(format!("{}/chat/completions", self.base_url)),
            )
            .json(&body)
            .send()
            .await
            .map_err(|e| AppError::ai(describe(&e)))?;
        let status = response.status();
        if !status.is_success() {
            let body: Value = response.json().await.unwrap_or(Value::Null);
            return Err(AppError::ai(rejection(status.as_u16(), &body)));
        }
        let mut parser = SseParser::default();
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| AppError::ai(describe(&e)))?;
            for text in parser.push(&chunk) {
                on_text(&text);
            }
            if parser.done {
                break;
            }
        }
        if parser.text.trim().is_empty() {
            return Err(AppError::ai("The model returned an empty answer."));
        }
        Ok(parser.text)
    }
}

fn describe(e: &reqwest::Error) -> String {
    if e.is_connect() {
        "The model provider could not be reached. Check the address in Settings.".into()
    } else if e.is_timeout() {
        "The model provider did not answer in time.".into()
    } else {
        format!("The connection to the model provider failed: {e}")
    }
}

fn rejection(status: u16, body: &Value) -> String {
    let detail = body["error"]["message"]
        .as_str()
        .or_else(|| body["error"].as_str())
        .unwrap_or("no detail given");
    format!("The model provider refused the request ({status}): {detail}")
}

impl ChatProvider for OpenAiCompatible {
    fn stream<'a>(
        &'a self,
        messages: Vec<Value>,
        on_text: TextSink<'a>,
        cancel: CancellationToken,
    ) -> ChatFuture<'a> {
        Box::pin(async move {
            tokio::select! {
                _ = cancel.cancelled() => Err(AppError::cancelled()),
                outcome = self.run(messages, on_text) => outcome,
            }
        })
    }
}

/// Incremental parser for the server-sent event stream of chat completions.
#[derive(Default)]
pub struct SseParser {
    buffer: Vec<u8>,
    pub text: String,
    pub done: bool,
}

impl SseParser {
    pub fn push(&mut self, bytes: &[u8]) -> Vec<String> {
        self.buffer.extend_from_slice(bytes);
        let mut pieces = Vec::new();
        while let Some(end) = self.buffer.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.buffer.drain(..=end).collect();
            let line = String::from_utf8_lossy(&line);
            let Some(data) = line.trim().strip_prefix("data:") else {
                continue;
            };
            let data = data.trim();
            if data == "[DONE]" {
                self.done = true;
                continue;
            }
            let Ok(event) = serde_json::from_str::<Value>(data) else {
                continue;
            };
            if let Some(text) = event["choices"][0]["delta"]["content"].as_str()
                && !text.is_empty()
            {
                self.text.push_str(text);
                pieces.push(text.to_string());
            }
        }
        pieces
    }
}

/// A scripted provider for automated tests. It is never offered as a connected model.
#[cfg(test)]
#[derive(Default)]
pub struct StubProvider {
    pub script: std::sync::Mutex<std::collections::VecDeque<Result<String>>>,
    pub requests: std::sync::Mutex<Vec<Vec<Value>>>,
    /// Replies chosen by a marker found in the request, for calls that run concurrently.
    pub by_marker: Vec<(String, Result<String>)>,
}

#[cfg(test)]
impl StubProvider {
    pub fn replying(replies: Vec<Result<String>>) -> Self {
        StubProvider {
            script: std::sync::Mutex::new(replies.into()),
            ..Default::default()
        }
    }
    pub fn matching(by_marker: Vec<(&str, Result<String>)>) -> Self {
        StubProvider {
            by_marker: by_marker
                .into_iter()
                .map(|(m, r)| (m.to_string(), r))
                .collect(),
            ..Default::default()
        }
    }
    pub fn request_text(&self, i: usize) -> String {
        self.requests.lock().unwrap()[i]
            .iter()
            .map(|m| m["content"].as_str().unwrap_or("").to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
impl ChatProvider for StubProvider {
    fn stream<'a>(
        &'a self,
        messages: Vec<Value>,
        on_text: TextSink<'a>,
        cancel: CancellationToken,
    ) -> ChatFuture<'a> {
        Box::pin(async move {
            if cancel.is_cancelled() {
                return Err(AppError::cancelled());
            }
            let all = messages
                .iter()
                .map(|m| m["content"].as_str().unwrap_or(""))
                .collect::<Vec<_>>()
                .join("\n");
            self.requests.lock().unwrap().push(messages);
            let reply = match self
                .by_marker
                .iter()
                .find(|(marker, _)| all.contains(marker))
            {
                Some((_, reply)) => reply.clone(),
                None => self
                    .script
                    .lock()
                    .unwrap()
                    .pop_front()
                    .unwrap_or_else(|| Ok("(no scripted reply)".into())),
            }?;
            let middle = reply
                .char_indices()
                .nth(reply.chars().count() / 2)
                .map(|(i, _)| i)
                .unwrap_or(0);
            on_text(&reply[..middle]);
            on_text(&reply[middle..]);
            Ok(reply)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_root_accepts_both_forms() {
        assert_eq!(
            api_root("http://127.0.0.1:8317"),
            "http://127.0.0.1:8317/v1"
        );
        assert_eq!(
            api_root("http://127.0.0.1:8317/v1/"),
            "http://127.0.0.1:8317/v1"
        );
    }

    #[test]
    fn parses_text_split_across_chunks() {
        let mut p = SseParser::default();
        assert!(
            p.push(b"data: {\"choices\":[{\"delta\":{\"content\":\"Hel")
                .is_empty()
        );
        let b = p.push(b"lo\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\" there\"}}]}\n\ndata: [DONE]\n\n");
        assert_eq!(b, vec!["Hello", " there"]);
        assert!(p.done);
        assert_eq!(p.text, "Hello there");
    }
}
