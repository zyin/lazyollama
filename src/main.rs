mod app;
mod ollama;
mod ui;

use anyhow::Result;
use app::{App, Focus};
use ollama::{ChatResponse, PullResponse};
use ratatui::{
    backend::CrosstermBackend,
    crossterm::{
        event::{self, Event, KeyCode, KeyEventKind},
        execute,
        terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    },
    Terminal,
};
use std::io;
use tokio::sync::mpsc;
use futures::StreamExt;

enum AppEvent {
    Terminal(Event),
    ChatChunk(ChatResponse),
    ChatDone,
    ChatError(String),
    PullProgress(PullResponse),
    PullDone,
    PullError(String),
    RefreshLocal,
}

#[tokio::main]
async fn main() -> Result<()> {
    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Create app and initialize models
    let mut app = App::new();
    let _ = app.refresh_local_models().await;

    let (tx, mut rx) = mpsc::channel(100);

    // Event loop clones
    let tx_poll = tx.clone();
    tokio::spawn(async move {
        loop {
            if event::poll(std::time::Duration::from_millis(100)).unwrap_or(false) {
                if let Ok(ev) = event::read() {
                    let _ = tx_poll.send(AppEvent::Terminal(ev)).await;
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    });

    let tx_refresh = tx.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            let _ = tx_refresh.send(AppEvent::RefreshLocal).await;
        }
    });

    loop {
        terminal.draw(|f| ui::render(f, &mut app))?;

        if let Some(event) = rx.recv().await {
            match event {
                AppEvent::Terminal(Event::Key(key)) => {
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Esc => break,
                            KeyCode::Tab => app.next_focus(),
                            KeyCode::BackTab => app.prev_focus(),
                            KeyCode::Up => app.prev_item(),
                            KeyCode::Down => app.next_item(),
                            KeyCode::Enter => {
                                if app.focus == Focus::RemoteResults {
                                    if let Some(model) = app.remote_models.get(app.selected_remote_index).cloned() {
                                        let ollama = app.ollama.clone();
                                        let tx_pull = tx.clone();
                                        let name = model.name.clone();
                                        
                                        // Trigger app state change
                                        let _ = app.handle_action().await;

                                        tokio::spawn(async move {
                                            match ollama.pull_model(&name).await {
                                                Ok(mut stream) => {
                                                    while let Some(res) = stream.next().await {
                                                        match res {
                                                            Ok(progress) => {
                                                                let _ = tx_pull.send(AppEvent::PullProgress(progress)).await;
                                                            }
                                                            Err(e) => {
                                                                let _ = tx_pull.send(AppEvent::PullError(e.to_string())).await;
                                                                break;
                                                            }
                                                        }
                                                    }
                                                    let _ = tx_pull.send(AppEvent::PullDone).await;
                                                }
                                                Err(e) => {
                                                    let _ = tx_pull.send(AppEvent::PullError(e.to_string())).await;
                                                }
                                            }
                                        });
                                    }
                                } else if app.focus == Focus::ChatInput && !app.chat_input.is_empty() {
                                    let model = app.current_model.clone();
                                    let messages = app.chat_messages.clone();
                                    let tx_chat = tx.clone();
                                    
                                    // Trigger app state change (thinking status)
                                    let _ = app.handle_action().await;

                                    if let Some(model_name) = model {
                                        let ollama = app.ollama.clone();
                                        tokio::spawn(async move {
                                            match ollama.chat_stream(&model_name, messages).await {
                                                Ok(mut stream) => {
                                                    while let Some(chunk_res) = stream.next().await {
                                                        match chunk_res {
                                                            Ok(chunk) => {
                                                                let _ = tx_chat.send(AppEvent::ChatChunk(chunk)).await;
                                                            }
                                                            Err(e) => {
                                                                let _ = tx_chat.send(AppEvent::ChatError(e.to_string())).await;
                                                                break;
                                                            }
                                                        }
                                                    }
                                                    let _ = tx_chat.send(AppEvent::ChatDone).await;
                                                }
                                                Err(e) => {
                                                    let _ = tx_chat.send(AppEvent::ChatError(e.to_string())).await;
                                                }
                                            }
                                        });
                                    }
                                } else {
                                    if let Err(e) = app.handle_action().await {
                                        app.status = format!("Error: {}", e);
                                    }
                                }
                            }
                            KeyCode::Char('d') if app.focus == Focus::LocalModels => {
                                if let Err(e) = app.handle_delete().await {
                                    app.status = format!("Error: {}", e);
                                }
                            }
                            KeyCode::Char('s') => {
                                if let Err(e) = app.start_ollama_service() {
                                    app.status = format!("Failed to start: {}", e);
                                }
                            }
                            KeyCode::Char(c) => {
                                match app.focus {
                                    Focus::RemoteSearch => app.search_input.push(c),
                                    Focus::ChatInput => app.chat_input.push(c),
                                    _ => {
                                        if c == 'q' {
                                            break;
                                        }
                                    }
                                }
                            }
                            KeyCode::Backspace => {
                                match app.focus {
                                    Focus::RemoteSearch => { app.search_input.pop(); },
                                    Focus::ChatInput => { app.chat_input.pop(); },
                                    _ => {}
                                }
                            }
                            _ => {}
                        }
                    }
                }
                AppEvent::PullProgress(progress) => {
                    if let Some(total) = progress.total {
                        app.pull_total = total;
                    }
                    if let Some(completed) = progress.completed {
                        app.pull_completed = completed;
                    }
                    app.status = format!("{}: {}/{}", progress.status, app.pull_completed, app.pull_total);
                }
                AppEvent::PullDone => {
                    app.pulling_model = None;
                    app.status = "Pull completed.".to_string();
                    let _ = app.refresh_local_models().await;
                }
                AppEvent::PullError(e) => {
                    app.pulling_model = None;
                    app.status = format!("Pull error: {}", e);
                }
                AppEvent::ChatChunk(chunk) => {
                    app.add_chat_chunk(chunk);
                    app.status = "Model is typing...".to_string();
                }
                AppEvent::ChatDone => {
                    app.is_streaming = false;
                    app.status = "Ready".to_string();
                }
                AppEvent::ChatError(e) => {
                    app.is_streaming = false;
                    app.status = format!("Chat error: {}", e);
                }
                AppEvent::RefreshLocal => {
                    let _ = app.refresh_local_models().await;
                }
                _ => {}
            }
        }
    }

    // Restore terminal
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    Ok(())
}
