use crate::ollama::{ChatMessage, ChatResponse, Model, OllamaClient};
use anyhow::Result;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Focus {
    RemoteSearch,
    RemoteResults,
    LocalModels,
    ChatInput,
}

pub struct App {
    pub focus: Focus,
    pub remote_models: Vec<Model>,
    pub local_models: Vec<Model>,
    pub chat_messages: Vec<ChatMessage>,
    pub chat_input: String,
    pub search_input: String,
    pub selected_remote_index: usize,
    pub selected_local_index: usize,
    pub ollama: OllamaClient,
    pub current_model: Option<String>,
    pub status: String,
    pub is_service_running: bool,
    pub is_streaming: bool,
    pub selected_chat_index: Option<usize>,
    pub pulling_model: Option<String>,
    pub pull_total: u64,
    pub pull_completed: u64,
}

impl App {
    pub fn new() -> Self {
        Self {
            focus: Focus::RemoteSearch,
            remote_models: vec![],
            local_models: vec![],
            chat_messages: vec![],
            chat_input: String::new(),
            search_input: String::new(),
            selected_remote_index: 0,
            selected_local_index: 0,
            ollama: OllamaClient::new("http://localhost:11434".to_string()),
            current_model: None,
            status: "Ready".to_string(),
            is_service_running: true,
            is_streaming: false,
            selected_chat_index: None,
            pulling_model: None,
            pull_total: 0,
            pull_completed: 0,
        }
    }

    pub async fn refresh_local_models(&mut self) -> Result<()> {
        match self.ollama.list_local_models().await {
            Ok(models) => {
                self.local_models = models;
                self.is_service_running = true;
            }
            Err(_) => {
                self.is_service_running = false;
                self.status = "Ollama service is not running!".to_string();
            }
        }
        Ok(())
    }

    pub fn next_focus(&mut self) {
        self.focus = match self.focus {
            Focus::RemoteSearch => Focus::RemoteResults,
            Focus::RemoteResults => Focus::LocalModels,
            Focus::LocalModels => Focus::ChatInput,
            Focus::ChatInput => Focus::RemoteSearch,
        };
    }

    pub fn prev_focus(&mut self) {
        self.focus = match self.focus {
            Focus::RemoteSearch => Focus::ChatInput,
            Focus::RemoteResults => Focus::RemoteSearch,
            Focus::LocalModels => Focus::RemoteResults,
            Focus::ChatInput => Focus::LocalModels,
        };
    }

    pub fn next_item(&mut self) {
        match self.focus {
            Focus::RemoteResults => {
                let len = self.remote_models.len();
                if len > 0 {
                    self.selected_remote_index = (self.selected_remote_index + 1) % len;
                }
            }
            Focus::LocalModels => {
                let len = self.local_models.len();
                if len > 0 {
                    self.selected_local_index = (self.selected_local_index + 1) % len;
                }
            }
            Focus::ChatInput => {
                let len = self.chat_messages.len();
                if len > 0 {
                    let current = self.selected_chat_index.unwrap_or(len - 1);
                    if current < len - 1 {
                        self.selected_chat_index = Some(current + 1);
                        if self.selected_chat_index == Some(len - 1) {
                            self.selected_chat_index = None;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    pub fn prev_item(&mut self) {
        match self.focus {
            Focus::RemoteResults => {
                let len = self.remote_models.len();
                if len > 0 {
                    if self.selected_remote_index == 0 {
                        self.selected_remote_index = len - 1;
                    } else {
                        self.selected_remote_index -= 1;
                    }
                }
            }
            Focus::LocalModels => {
                let len = self.local_models.len();
                if len > 0 {
                    if self.selected_local_index == 0 {
                        self.selected_local_index = len - 1;
                    } else {
                        self.selected_local_index -= 1;
                    }
                }
            }
            Focus::ChatInput => {
                let len = self.chat_messages.len();
                if len > 0 {
                    let current = self.selected_chat_index.unwrap_or(len - 1);
                    self.selected_chat_index = Some(current.saturating_sub(1));
                }
            }
            _ => {}
        }
    }

    pub async fn handle_action(&mut self) -> Result<()> {
        match self.focus {
            Focus::RemoteSearch => {
                let query = self.search_input.trim().to_string();
                if !query.is_empty() {
                    self.status = format!("Searching for {}...", query);
                    match self.ollama.search_remote_models(&query).await {
                        Ok(mut models) => {
                            let local_names: std::collections::HashSet<_> = self.local_models.iter().map(|m| &m.name).collect();
                            models.retain(|m| !local_names.contains(&m.name));
                            
                            self.remote_models = models;
                            self.status = format!("Found {} models.", self.remote_models.len());
                            self.focus = Focus::RemoteResults;
                            self.selected_remote_index = 0;
                        }
                        Err(e) => {
                            self.status = format!("Search error: {}", e);
                        }
                    }
                }
            }
            Focus::RemoteResults => {
                if !self.is_service_running {
                    self.status = "Ollama service is not running! Press [s] to start.".to_string();
                } else if let Some(model) = self.remote_models.get(self.selected_remote_index).cloned() {
                    self.status = format!("Pulling {}...", model.name);
                    self.pulling_model = Some(model.name.clone());
                    self.pull_total = 0;
                    self.pull_completed = 0;
                    // Actual pull streaming will be handled in main.rs
                }
            }
            Focus::LocalModels => {
                if let Some(model) = self.local_models.get(self.selected_local_index).cloned() {
                    self.current_model = Some(model.name.clone());
                    self.focus = Focus::ChatInput;
                    self.status = format!("Running {}.", model.name);
                }
            }
            Focus::ChatInput => {
                let input = self.chat_input.clone();
                if !input.is_empty() && self.current_model.is_some() {
                    let user_msg = ChatMessage { role: "user".to_string(), content: input };
                    self.chat_messages.push(user_msg.clone());
                    self.chat_input.clear();
                    
                    self.status = "Model is thinking...".to_string();
                    self.is_streaming = true;
                    self.selected_chat_index = None; // Reset to auto-scroll
                }
            }
        }
        Ok(())
    }

    pub fn add_chat_chunk(&mut self, chunk: ChatResponse) {
        if self.chat_messages.last().map(|m| m.role == "assistant").unwrap_or(false) {
            if let Some(msg) = self.chat_messages.last_mut() {
                msg.content.push_str(&chunk.message.content);
            }
        } else {
            self.chat_messages.push(chunk.message);
        }
        // Auto-scroll to bottom if not manually scrolling
        if self.selected_chat_index.is_none() {
            // Keep it None to indicate "at bottom"
        }
    }

    pub async fn handle_delete(&mut self) -> Result<()> {
        if self.focus == Focus::LocalModels {
            if let Some(model) = self.local_models.get(self.selected_local_index).cloned() {
                self.status = format!("Deleting {}...", model.name);
                self.ollama.delete_model(&model.name).await?;
                self.status = format!("Deleted {}.", model.name);
                self.refresh_local_models().await?;
                if self.selected_local_index >= self.local_models.len() && !self.local_models.is_empty() {
                    self.selected_local_index = self.local_models.len() - 1;
                }
            }
        }
        Ok(())
    }

    pub fn start_ollama_service(&mut self) -> Result<()> {
        self.status = "Attempting to start Ollama service...".to_string();
        match std::process::Command::new("ollama")
            .arg("serve")
            .spawn() {
            Ok(_) => {
                self.status = "Ollama start command sent.".to_string();
            }
            Err(e) => {
                self.status = format!("Failed to launch ollama: {}", e);
            }
        }
        Ok(())
    }
}
