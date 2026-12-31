use crate::model::FocusPageFields;
use crate::model::FocusPageState;
use crate::model::UserMode;
use ratatui::Frame;
use ratatui::layout::Constraint;
use ratatui::layout::Layout;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::style::Modifier;
use ratatui::style::Style;
use ratatui::widgets::Block;
use ratatui::widgets::Padding;
use ratatui_textarea::TextArea;

pub fn render_focus_page(
    frame: &mut Frame,
    main: Rect,
    state: &mut FocusPageState,
) {
    let layout = Layout::vertical(vec![
        Constraint::Length(3),
        //    Constraint::Percentage(30),
        Constraint::Fill(1),
    ])
    .split(main);

    let tags_area = layout[0];
    state.tags.set_block(
        Block::bordered()
            .title(" Tags ")
            .padding(Padding::horizontal(1))
            .border_style(get_border_style_on_selected(
                FocusPageFields::Tags,
                &state.field,
                &state.mode,
            )),
    );
    set_read_only_style(
        &mut state.tags,
        &FocusPageFields::Tags,
        &state.field,
        &state.mode,
    );
    frame.render_widget(&state.tags, tags_area);

    let brief_area = layout[1];
    state.brief.set_block(
        Block::bordered()
            .title(" Brief ")
            .padding(Padding::uniform(1))
            .border_style(get_border_style_on_selected(
                FocusPageFields::Brief,
                &state.field,
                &state.mode,
            )),
    );
    set_read_only_style(
        &mut state.brief,
        &FocusPageFields::Brief,
        &state.field,
        &state.mode,
    );
    frame.render_widget(&state.brief, brief_area);
}

fn set_read_only_style(
    widget: &mut TextArea<'static>,
    target: &FocusPageFields,
    selected: &FocusPageFields,
    mode: &UserMode,
) {
    widget.set_cursor_line_style(Style::default());
    if target == selected && *mode == UserMode::Typing {
        widget.set_cursor_style(
            Style::default().add_modifier(Modifier::UNDERLINED),
        );
    } else {
        widget.set_cursor_style(Style::default());
    }
}

fn get_border_style_on_selected(
    target: FocusPageFields,
    selected: &FocusPageFields,
    mode: &UserMode,
) -> Style {
    if target == *selected {
        match mode {
            UserMode::Navigating => Style::default().fg(Color::Green),
            UserMode::Typing => Style::default().fg(Color::Red),
        }
    } else {
        Style::default()
    }
}
