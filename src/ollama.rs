use serde::{Deserialize, Serialize};
use anyhow::Result;
use reqwest::{Client, header};
use scraper::{Html, Selector};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Model {
    pub name: String,
    pub description: Option<String>,
    pub details: Option<ModelDetails>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ModelDetails {
    pub format: String,
    pub family: String,
    pub families: Option<Vec<String>>,
    pub parameter_size: String,
    pub quantization_level: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PullResponse {
    pub status: String,
    pub digest: Option<String>,
    pub total: Option<u64>,
    pub completed: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct TagsResponse {
    models: Vec<Model>,
}

#[derive(Clone)]
pub struct OllamaClient {
    client: Client,
    base_url: String,
}

impl OllamaClient {
    pub fn new(base_url: String) -> Self {
        Self {
            client: Client::new(),
            base_url,
        }
    }

    pub async fn list_local_models(&self) -> Result<Vec<Model>> {
        let url = format!("{}/api/tags", self.base_url);
        let resp = self.client.get(url).send().await?.json::<TagsResponse>().await?;
        Ok(resp.models)
    }

    pub async fn pull_model(&self, name: &str) -> Result<impl futures::Stream<Item = Result<PullResponse>>> {
        let url = format!("{}/api/pull", self.base_url);
        let payload = serde_json::json!({ "name": name, "stream": true });
        
        let stream = self.client.post(url)
            .json(&payload)
            .send()
            .await?
            .bytes_stream();

        Ok(futures::StreamExt::map(stream, |res| {
            let bytes = res.map_err(anyhow::Error::from)?;
            serde_json::from_slice::<PullResponse>(&bytes).map_err(anyhow::Error::from)
        }))
    }

    pub async fn delete_model(&self, name: &str) -> Result<()> {
        let url = format!("{}/api/delete", self.base_url);
        let payload = serde_json::json!({ "name": name });
        self.client.delete(url).json(&payload).send().await?;
        Ok(())
    }

    pub async fn chat_stream(&self, model: &str, messages: Vec<ChatMessage>) -> Result<impl futures::Stream<Item = Result<ChatResponse>>> {
        let url = format!("{}/api/chat", self.base_url);
        let payload = ChatRequest {
            model: model.to_string(),
            messages,
            stream: true,
        };

        let stream = self.client.post(url)
            .json(&payload)
            .send()
            .await?
            .bytes_stream();

        Ok(futures::StreamExt::map(stream, |res| {
            let bytes = res.map_err(anyhow::Error::from)?;
            serde_json::from_slice::<ChatResponse>(&bytes).map_err(anyhow::Error::from)
        }))
    }

    pub async fn search_remote_models(&self, query: &str) -> Result<Vec<Model>> {
        let url = format!("https://ollama.com/search?q={}", query);
        let mut headers = header::HeaderMap::new();
        
        // Headers from user request
        headers.insert("User-Agent", "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/145.0.0.0 Safari/537.36".parse()?);
        headers.insert("Accept", "*/*".parse()?);
        headers.insert("Accept-Encoding", "gzip, deflate, br, zstd".parse()?);
        headers.insert("Accept-Language", "en-US,en;q=0.9,zh-CN;q=0.8,zh;q=0.7".parse()?);
        headers.insert("Cookie", "aid=b0dc0943-3771-45c4-b022-ad8009d7a6cd".parse()?);
        headers.insert("DNT", "1".parse()?);
        headers.insert("HX-Current-URL", "https://ollama.com/".parse()?);
        headers.insert("HX-Request", "true".parse()?);
        headers.insert("HX-Target", "searchpreview".parse()?);
        headers.insert("HX-Trigger", "search".parse()?);
        headers.insert("HX-Trigger-Name", "q".parse()?);
        headers.insert("Priority", "u=1, i".parse()?);
        headers.insert("Referer", "https://ollama.com/".parse()?);
        headers.insert("Sec-CH-UA", "\"Not:A-Brand\";v=\"99\", \"Google Chrome\";v=\"145\", \"Chromium\";v=\"145\"".parse()?);
        headers.insert("Sec-CH-UA-Mobile", "?0".parse()?);
        headers.insert("Sec-CH-UA-Platform", "\"Linux\"".parse()?);
        headers.insert("Sec-Fetch-Dest", "empty".parse()?);
        headers.insert("Sec-Fetch-Mode", "cors".parse()?);
        headers.insert("Sec-Fetch-Site", "same-origin".parse()?);

        let resp = self.client.get(url)
            .headers(headers)
            .send()
            .await?
            .text()
            .await?;

        let document = Html::parse_document(&resp);
        let result_selector = Selector::parse("div[result]").unwrap();
        let title_selector = Selector::parse("span[x-test-search-preview-response-title]").unwrap();
        let desc_selector = Selector::parse("p.text-xs.text-gray-600.truncate").unwrap();

        let mut models = Vec::new();
        for element in document.select(&result_selector) {
            let name = element
                .select(&title_selector)
                .next()
                .map(|e| e.text().collect::<String>().trim().to_string())
                .unwrap_or_default();

            let description = element
                .select(&desc_selector)
                .next()
                .map(|e| e.text().collect::<String>().trim().to_string());

            if !name.is_empty() {
                models.push(Model {
                    name,
                    description,
                    details: None,
                });
            }
        }

        Ok(models)
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<ChatMessage>,
    stream: bool,
}

#[derive(Debug, Deserialize)]
pub struct ChatResponse {
    pub message: ChatMessage,
}
