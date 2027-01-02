//use std::cell::RefCell;
//use std::rc::Rc;

use ratatui::Frame;
use ratatui::layout::Constraint;
use ratatui::layout::Direction;
use ratatui::layout::Layout;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::style::Style;
use ratatui::widgets::Block;
use ratatui::widgets::Borders;
use ratatui::widgets::Padding;
use ratatui::widgets::{Row, Table, TableState};

use crate::model::{BurstPageState, Scheduler};

pub fn render_burst_page(
    frame: &mut Frame,
    main: Rect,
    state: &mut BurstPageState,
) {
    let mut table_state = TableState::default();
    table_state.select(state.table_idx);

    let header = Row::new(["Tags", "Task", "State"])
        .style(Style::new().bold())
        .bottom_margin(1);

    let bq = Scheduler::get_sorted_bq(&state.wq);
    let bq_rows = bq
        .into_iter()
        .map(|wi| {
            let lines =
                wi.brief.split("\n").map(String::from).collect::<Vec<String>>();
            let head = lines[0].clone();
            return Row::new([
                wi.tags.clone(),
                head,
                format!("{:?}", wi.state),
            ]);
        })
        .collect::<Vec<_>>();

    let mut constraints = Vec::new();
    constraints.push(Constraint::Percentage(50));
    constraints.push(Constraint::Fill(1));

    let direction = if main.width >= 80 {
        Direction::Horizontal
    } else {
        Direction::Vertical
    };

    let layout = Layout::default()
        .direction(direction)
        .constraints(constraints)
        .split(main);

    let table_area = layout[0];
    let wi_area = layout[1];

    let widths = [
        Constraint::Percentage(20),
        Constraint::Percentage(60),
        Constraint::Percentage(10),
    ];
    let table = Table::new(bq_rows, widths)
        .header(header)
        .column_spacing(1)
        .row_highlight_style(Style::new().on_black().bold())
        .column_highlight_style(Color::Gray)
        .cell_highlight_style(Style::new().reversed().yellow())
        .block(Block::new().borders(Borders::ALL).title(" Burst queue "));

    frame.render_stateful_widget(table, table_area, &mut table_state);

    state.brief.set_block(
        Block::bordered()
            .title(format!(" Brief | {} ", state.tags))
            .padding(Padding::uniform(1)),
    );

    state.brief.set_cursor_style(Style::default());
    state.brief.set_cursor_line_style(Style::default());
    frame.render_widget(&state.brief, wi_area);
}
