use ratatui::Frame;
use ratatui::layout::Constraint;
use ratatui::layout::Layout;
use ratatui::layout::Rect;
use ratatui::prelude::Stylize;
use ratatui::style::Color;
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::text::Span;
use ratatui::widgets::Block;
use ratatui::widgets::Borders;
use ratatui::widgets::Padding;
use ratatui::widgets::Paragraph;
use ratatui::widgets::{Row, Table, TableState};
use ratatui_textarea::TextArea;

use crate::model::{AnalyticsPageState, Scheduler, WorkItemState};

pub fn render_analytics(
    frame: &mut Frame,
    main: Rect,
    state: &mut AnalyticsPageState,
) {
    let mut wq_rows: Vec<Row> = Vec::new();
    let mut bq_rows = Vec::new();
    let tags = state.get_tags();
    let items = state.get_items();

    items
        .into_iter()
        .clone()
        .filter(|wi| {
            let mut selected_tag = "".to_string();
            if state.show_tag_nav && tags.len() > 0 {
                selected_tag = tags[state.tag_nav_idx].to_string();
            }
            return wi.tags.contains(&selected_tag);
        })
        .for_each(|wi| {
            let lines =
                wi.brief.split("\n").map(String::from).collect::<Vec<String>>();
            let head = lines[0].clone();
            if wi.state == WorkItemState::Completed {
                wq_rows.push(Row::new([
                    wi.wid.clone(),
                    wi.tags.clone(),
                    head.clone(),
                    format!("{:?}", wi.state),
                ]));
            }
        });

    let bq = Scheduler::get_sorted_bq(&state.wq.clone());
    bq.into_iter().for_each(|wi| {
        let lines =
            wi.brief.split("\n").map(String::from).collect::<Vec<String>>();
        let head = lines[0].clone();
        let order = match wi.order {
            Some(n) => format!("{:?}", n),
            None => "".to_string(),
        };
        bq_rows.push(Row::new([wi.wid.clone(), head, wi.tags.clone(), order]));
    });

    let mut verticals = Vec::new();
    verticals.push(Constraint::Percentage(if state.preview_bq {
        20
    } else {
        0
    }));
    verticals.push(Constraint::Percentage(
        if state.show_brief && wq_rows.len() > 0 { 30 } else { 0 },
    ));
    verticals.push(Constraint::Length(if state.show_tag_nav { 3 } else { 0 }));
    verticals.push(Constraint::Fill(1));
    let vlayout = Layout::vertical(verticals).split(main);

    if state.show_brief {
        let wq = state.get_items();
        if let Some(idx) = state.wq_table_idx {
            if wq.len() > 0 {
                let wi = wq[idx].clone();
                let mut brief = TextArea::from(
                    vec![
                        wi.brief.lines().map(String::from).collect::<Vec<_>>(),
                    ]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>(),
                );
                brief.set_block(
                    Block::bordered()
                        .title(" Preview ")
                        .padding(Padding::uniform(1)),
                );
                brief.set_cursor_line_style(Style::default());
                brief.set_cursor_style(Style::default());
                frame.render_widget(&brief, vlayout[1]);
            }
        }
    }

    if state.show_tag_nav {
        let mut spans = Vec::new();
        for (i, tag) in tags.into_iter().enumerate() {
            if i > 0 {
                spans.push(Span::raw(format!(" ")));
            }
            let span = Span::raw(format!("{}", tag));
            if i == state.tag_nav_idx {
                spans.push(span.bold().green());
            } else {
                spans.push(span)
            }
        }
        let line = Line::from(spans);
        let paragraph = Paragraph::new(line).block(
            Block::bordered().title(" Tags ").padding(Padding::horizontal(1)),
        );
        frame.render_widget(&paragraph, vlayout[2]);
    }

    if state.preview_bq {
        let mut bq_table_state = TableState::default();

        let bq_header = Row::new(["ID", "Tags", "Task", "Order"])
            .style(Style::new().bold())
            .bottom_margin(1);

        let bq_widths = [
            Constraint::Percentage(10),
            Constraint::Percentage(30),
            Constraint::Percentage(50),
            Constraint::Percentage(10),
        ];

        let bq_table = Table::new(bq_rows, bq_widths)
            .header(bq_header)
            .column_spacing(1)
            .row_highlight_style(Style::new().on_black().bold())
            .column_highlight_style(Color::Gray)
            .cell_highlight_style(Style::new().reversed().yellow())
            .block(
                Block::new()
                    .borders(Borders::ALL)
                    .title(" Burst queue ")
                    .padding(Padding::horizontal(1)),
            );

        frame.render_stateful_widget(bq_table, vlayout[0], &mut bq_table_state);
    }

    let mut wq_table_state = TableState::default();
    wq_table_state.select(state.wq_table_idx);

    let wq_header = Row::new(["ID", "Task", "Tags", "State"])
        .style(Style::new().bold())
        .bottom_margin(1);

    let wq_widths = [
        Constraint::Percentage(10),
        Constraint::Percentage(30),
        Constraint::Percentage(50),
        Constraint::Percentage(10),
    ];

    let wq_table = Table::new(wq_rows, wq_widths)
        .header(wq_header)
        .column_spacing(1)
        .row_highlight_style(Style::new().on_black().bold())
        .column_highlight_style(Color::Gray)
        .cell_highlight_style(Style::new().reversed().yellow())
        .block(
            Block::new()
                .borders(Borders::ALL)
                .title(" Work queue ")
                .padding(Padding::horizontal(1)),
        );

    frame.render_stateful_widget(wq_table, vlayout[3], &mut wq_table_state);
}
