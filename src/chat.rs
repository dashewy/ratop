use reqwest;
use serde::{Deserialize, Serialize};
use serde_json;
use std::error::Error;

#[derive(Debug, Deserialize)]
pub struct TagResp {
    pub models: Vec<Model>,
}

// based on ollama /api/tags
#[derive(Debug, Deserialize)]
pub struct Model {
    pub name: String,
    pub model: String,
    pub size: u64,
    pub details: ModelDetails,
}

#[derive(Debug, Deserialize)]
pub struct ModelDetails {
    pub family: String,
    pub parameter_size: String,
    pub quantization_level: String,
}

pub async fn get_models(host: &str) -> Result<TagResp, Box<dyn Error + Send + Sync>> {
    let endpoint = format!("http://{}/api/tags", host);
    let body = reqwest::get(endpoint).await?.text().await?;
    let data: TagResp = serde_json::from_str(&body)?;

    Ok(data)
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Chat {
    pub model: String,
    pub messages: Vec<Message>,
    stream: bool, // stops decoding errors
    think: bool,
}

// this is used on send and recieve for chat
#[derive(Debug, Deserialize, Serialize)]
pub struct Message {
    // leaving this user now, need to understand how to use the others better
    // ollama enum (system, user, assistant, tool)
    pub role: String,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thinking: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ChatResp {
    pub model: String,
    pub created_at: String,
    pub message: Message,
    pub done: bool,
    pub done_reason: String,
    pub total_duration: u64,
    pub load_duration: u64,
    pub prompt_eval_count: u64,
    pub prompt_eval_duration: u64,
    pub eval_count: u64,
    pub eval_duration: u64,
}

pub async fn chat(
    host: &str,
    model: String,
    role: String,
    content: String,
) -> Result<ChatResp, Box<dyn Error + Send + Sync>> {
    let endpoint = format!("http://{}/api/chat", host);
    let client = reqwest::Client::new();
    let chat = Chat {
        model: model,
        messages: vec![Message {
            role: role,
            content: content,
            thinking: None,
        }],
        stream: true, // default decode errors possible
        think: true,  // doesnt seem to be working not streaming thinking like in zed
                      // maybe bytes_stream maybe the right tool here
    };

    let res: ChatResp = client
        .post(&endpoint)
        .json(&chat)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    Ok(res)
}
