use crate::app::{App, Focus};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, List, ListItem, Paragraph},
    Frame,
};

pub fn render(frame: &mut Frame, app: &mut App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(1)])
        .split(frame.area());

    let main_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(chunks[0]);

    render_left_column(frame, app, main_chunks[0]);
    render_right_column(frame, app, main_chunks[1]);
    render_status_bar(frame, app, chunks[1]);
}

fn render_left_column(frame: &mut Frame, app: &mut App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Remote Search
            Constraint::Percentage(40), // Search Results
            Constraint::Percentage(40), // Local Models
        ])
        .split(area);

    // 1 Remote Search
    let search_style = if app.focus == Focus::RemoteSearch {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    };
    let search_input = Paragraph::new(app.search_input.as_str())
        .block(Block::default()
            .borders(Borders::ALL)
            .title("1 Remote")
            .border_style(search_style));
    frame.render_widget(search_input, chunks[0]);

    // 2 Search Models
    let results_style = if app.focus == Focus::RemoteResults {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    };
    let results: Vec<ListItem> = app.remote_models
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let item_style = if i == app.selected_remote_index && app.focus == Focus::RemoteResults {
                Style::default().bg(Color::DarkGray).add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            let desc = m.description.as_deref().unwrap_or("No description available.");
            ListItem::new(vec![
                Line::from(vec![
                    Span::styled(format!("{:<15}", m.name), item_style),
                    Span::raw(" [Pull]"),
                ]),
                Line::from(Span::styled(format!("  {}", desc), Style::default().fg(Color::Gray).add_modifier(Modifier::ITALIC))),
            ])
        })
        .collect();
    let results_list = List::new(results)
        .block(Block::default()
            .borders(Borders::ALL)
            .title("2 Search Models")
            .border_style(results_style));
    frame.render_widget(results_list, chunks[1]);

    // 3 Local Models
    let local_style = if app.focus == Focus::LocalModels {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    };
    let local: Vec<ListItem> = app.local_models
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let item_style = if i == app.selected_local_index && app.focus == Focus::LocalModels {
                Style::default().bg(Color::DarkGray).add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            ListItem::new(Line::from(vec![
                Span::styled(format!("{:<15}", m.name), item_style),
                Span::raw(" [Run] [Del]"),
            ]))
        })
        .collect();
    let local_list = List::new(local)
        .block(Block::default()
            .borders(Borders::ALL)
            .title("3 Local Models")
            .border_style(local_style));
    frame.render_widget(local_list, chunks[2]);
}

fn render_right_column(frame: &mut Frame, app: &mut App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0), // Chat Log
            Constraint::Length(3), // Chat Input
        ])
        .split(area);

    // 4 Chat Log
    let chat_log: Vec<ListItem> = app.chat_messages
        .iter()
        .map(|m| {
            let color = if m.role == "user" { Color::Green } else { Color::Blue };
            ListItem::new(vec![
                Line::from(Span::styled(format!("{}:", m.role), Style::default().fg(color).add_modifier(Modifier::BOLD))),
                Line::from(Span::raw(&m.content)),
                Line::from(""),
            ])
        })
        .collect();
    let chat_title = format!("4 Chat - {}", app.current_model.as_deref().unwrap_or("None"));
    let chat_list = List::new(chat_log)
        .block(Block::default()
            .borders(Borders::ALL)
            .title(chat_title));
    
    let mut state = ratatui::widgets::ListState::default();
    if !app.chat_messages.is_empty() {
        let selected = app.selected_chat_index.unwrap_or(app.chat_messages.len().saturating_sub(1));
        state.select(Some(selected));
    }
    frame.render_stateful_widget(chat_list, chunks[0], &mut state);

    // Chat Input
    let input_style = if app.focus == Focus::ChatInput {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    };
    let input = Paragraph::new(app.chat_input.as_str())
        .block(Block::default()
            .borders(Borders::ALL)
            .title("Input (Enter to Send)")
            .border_style(input_style));
    frame.render_widget(input, chunks[1]);
}

fn render_status_bar(frame: &mut Frame, app: &mut App, area: Rect) {
    if let Some(model_name) = &app.pulling_model {
        let percent = if app.pull_total > 0 {
            (app.pull_completed as f64 / app.pull_total as f64 * 100.0) as u16
        } else {
            0
        };
        let label = format!("Pulling {}: {}%", model_name, percent);
        let gauge = Gauge::default()
            .block(Block::default().borders(Borders::ALL).title("Pull Progress"))
            .gauge_style(Style::default().fg(Color::Yellow).bg(Color::Black).add_modifier(Modifier::ITALIC))
            .percent(percent)
            .label(label);
        frame.render_widget(gauge, area);
        return;
    }

    let service_status = if app.is_service_running {
        Span::styled(" ● Running", Style::default().fg(Color::Green))
    } else {
        Span::styled(" ○ Stopped", Style::default().fg(Color::Red))
    };

    let status = Paragraph::new(Line::from(vec![
        Span::styled(" Service: ", Style::default().add_modifier(Modifier::BOLD)),
        service_status,
        Span::styled(" | Status: ", Style::default().add_modifier(Modifier::BOLD)),
        Span::raw(&app.status),
        Span::raw(" | [Tab] Focus | [Enter] Action | [d] Del | [s] Start | [Esc] Exit"),
    ]))
    .style(Style::default().bg(Color::Blue).fg(Color::White));
    frame.render_widget(status, area);
}
