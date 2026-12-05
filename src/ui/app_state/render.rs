use crate::history::{FieldHandle, HistoryLog};
use crate::problem::RunResult;
use crate::ui::app_element::AppElement;
use crate::ui::app_state::AppState;
use crate::ui::app_state::runner::RunnerState;
use crate::ui::main_view::MainViewTab;
use itertools::FoldWhile::{Continue, Done};
use itertools::Itertools;
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Margin, Rect, Spacing};
use ratatui::prelude::{Line, Span, Style, Text, Widget};
use ratatui::symbols::merge::MergeStrategy;
use ratatui::widgets::{Block, Clear, List, ListDirection, ListItem, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState, Tabs};
use std::fmt::{Debug, Display};
use std::ops::RangeInclusive;
use ratatui::style::{Color, Modifier};
use strum::IntoEnumIterator;

#[derive(Debug, Eq, PartialEq, Copy, Clone)]
pub enum FieldDataShape {
    BoundingBox(usize, usize),
    UniformBox(usize, usize),
}

impl FieldDataShape {
    fn measure_rect(data: &Text) -> FieldDataShape {
        let mut uniform = true;
        let mut height = 0;
        let mut width = 0;
        let mut prev_width = None;
        for line in &data.lines {
            let line_width = line.width();

            uniform &= prev_width.is_none_or(|prev| prev == line_width);
            width = width.max(line_width);
            height += 1;
            prev_width = Some(line_width)
        }

        if uniform {
            FieldDataShape::UniformBox(width, height)
        } else {
            FieldDataShape::BoundingBox(width, height)
        }
    }

    fn size(&self) -> (usize, usize) {
        match self {
            FieldDataShape::BoundingBox(width, height) => (*width, *height),
            FieldDataShape::UniformBox(width, height) => (*width, *height),
        }
    }

    fn is_square(&self) -> bool {
        let (width, height) = self.size();
        width == height
    }

    fn hint_canvas(&self) -> bool {
        // This is kind of arbitrary
        match *self {
            FieldDataShape::BoundingBox(width, height)
                => width.min(height) > 10,
            FieldDataShape::UniformBox(width, height)
                => width.min(height) > 4
        }
    }
}

#[derive(Clone)]
pub enum DiffStrategy {
    None,
    ShowPast(usize),
    ShowFuture(usize),
    ShowBoth(usize, usize)
}

impl DiffStrategy {
    fn bg_colour_from_iter<I: Iterator<Item=isize>>(offsets: I) -> Option<Color> {
        let offset = offsets
            .sorted_by_key(|offset| (offset.abs_diff(0), offset.is_positive()))
            .next()?;

        Self::bg_colour(offset)
    }

    fn bg_colour(offset: isize) -> Option<Color> {
        match offset.clamp(-2, 2) {
            -2 => Some(Color::Green),
            -1 => Some(Color::LightGreen),
            1 => Some(Color::LightBlue),
            2 => Some(Color::Blue),
            _ => None
        }
    }

    fn styled_chars<'a>(text: Text) -> Vec<Vec<Span<'a>>> {
        text.lines
            .iter()
            .map(|line| {
                line
                .iter()
                .flat_map(|span| {
                    span.content.chars()
                        .map(|ch| Span::styled(
                            ch.to_string(),
                            span.style
                        ))
                }).collect()
            }).collect()
    }

    fn visualise<'a, F : Fn(usize) -> Option<Text<'a>>>(
        &self,
        get_item: F,
        selected: usize
    ) -> Text<'a> {
        let (prev_count, next_count) = match &self {
            DiffStrategy::None => (0, 0),
            DiffStrategy::ShowPast(prev) => (*prev as isize, 0),
            DiffStrategy::ShowFuture(next) => (0, *next as isize),
            DiffStrategy::ShowBoth(prev, next) => (*prev as isize, *next as isize)
        };

        let selected_item = get_item(selected).unwrap_or_default();

        let item_neighbours: Vec<(isize, Vec<Vec<_>>)> = (-prev_count..=next_count)
            .filter(|offset| *offset != 0)
            .filter_map(|offset| {
                let index = selected.checked_add_signed(offset)?;
                let item = get_item(index)?;
                if item.width() != selected_item.width() || item.height() != selected_item.height() {
                    return None;
                }

                Some((offset, Self::styled_chars(item)))
            }).collect();
        let selected_chars = Self::styled_chars(selected_item);

        let output = selected_chars
            .into_iter()
            .enumerate()
            .map(|(line_index, line)| Line::from(
                line
                    .into_iter()
                    .enumerate()
                    .map(|(char_index, current)| {
                        let diff_neighbours = item_neighbours
                            .iter()
                            .filter_map(|(offset, neighbour)|
                                neighbour
                                    .get(line_index)
                                    .and_then(|neighbour_line| neighbour_line.get(char_index))
                                    .filter(|neighbour| neighbour.content != current.content)
                                    .map(|span| (offset, span))
                            );

                        let bg_colour = Self::bg_colour_from_iter(
                            diff_neighbours.map(|(offset, _)| *offset)
                        );

                        let current_style = current.style.clone();
                        match bg_colour {
                            Some(bg_colour) => current.style(
                                current_style.bg(bg_colour).fg(Color::White)
                            ),
                            None => current,
                        }
                    })
                    .collect::<Vec<Span>>()
            )).collect::<Vec<_>>();

        Text::from(output)
    }
}

struct ExternalTextData {}

impl ExternalTextData {
    fn parse(data: &str) -> Text<'_> {
        ansi_to_tui::IntoText::into_text(&data).unwrap_or(Text::from(data))
    }

    fn collect_height<'a, I: Iterator<Item = &'a str>>(
        iter: I,
        threshold: usize,
        backwards: bool
    ) -> Text<'a> {
        let mut output = Vec::with_capacity(threshold);

        'outer: for item in iter {
            let mut item_lines = Self::parse(item).lines;

            if backwards {
                item_lines.reverse();
            }

            for line in item_lines {
                output.push(line);
                if output.len() >= threshold {
                    break 'outer;
                }
            }
        }

        if backwards {
            output.reverse();
        }

        Text::from(output)
    }
}


impl<'a, Input, Output, ExampleInput> AppState<'a, Input, Output, ExampleInput>
where
    Input: Clone + TryFrom<ExampleInput> + Debug + Sync + Send + 'static,
    ExampleInput: Clone + Display + Sync + Send,
    Output: Clone + PartialEq + Debug + Sync + Send + 'static
{
    pub(crate) fn render(&mut self, frame: &mut Frame) {
        let main_block = Block::bordered()
            .title(self.problem.name())
            .title_alignment(Alignment::Center);
        let remainder = main_block.inner(frame.area());
    
        frame.render_widget(
            main_block,
            frame.area()
        );
    
    
        let (help_area, example_area, solution_area, remainder) = {
            let help_layout = Layout::vertical(vec![
                Constraint::Fill(1),
                Constraint::Length(1)
            ]).split(remainder);
    
            let horz_layout = Layout::horizontal(vec![
                Constraint::Ratio(1, 5),
                Constraint::Fill(1),
            ]).split(help_layout[0]);
    
            let vert_layout = Layout::vertical(vec![
                Constraint::Ratio(1, 2),
                Constraint::Ratio(1, 2),
            ]).split(horz_layout[0]);
    
            (help_layout[1], vert_layout[0], vert_layout[1], horz_layout[1])
        };
    
        frame.render_widget(
            self.help_widget(),
            help_area
        );
    
        self.solution_widget(frame, solution_area);
    
        self.example_widget(frame, example_area);
    
        self.main_view(frame, remainder);
    }
    
    fn help_widget(&self) -> impl Widget {
        format!("Example: {:?}, Solver: {:?}", self.list_state_example.selected(), self.list_state_solver.selected())
    }
    
    fn solution_widget(&mut self, frame: &mut Frame, area: Rect) {
        let block_style = match self.focused_element {
            AppElement::SolverCollection => Style::new().yellow(),
            _ => Style::new().white()
        };
    
        let widget = List::new(self.problem.get_solution_names().map(|name| name.as_str()))
            .block(Block::bordered().title("Solution").style(block_style))
            .style(Style::default().gray())
            .highlight_symbol("> ")
            .highlight_style(Style::default().white())
            .direction(ListDirection::TopToBottom)
            .scroll_padding(3);
    
        frame.render_stateful_widget(
            widget,
            area,
            &mut self.list_state_solver
        );
    }
    
    fn example_widget(&mut self, frame: &mut Frame, area: Rect) {
        let block_style = match self.focused_element {
            AppElement::ExampleCollection => Style::new().yellow(),
            _ => Style::new().white()
        };
    
        let widget = List::new(self.problem.get_examples())
            .block(Block::bordered().title("Example").style(block_style))
            .style(Style::default().gray())
            .highlight_symbol("> ")
            .highlight_style(Style::default().white())
            .direction(ListDirection::TopToBottom)
            .scroll_padding(3);
    
        frame.render_stateful_widget(
            widget,
            area,
            &mut self.list_state_example
        );
    }
    
    fn main_view(&mut self, frame: &mut Frame, area: Rect) {
        let (tab_area, view_area) = {
            let layout = Layout::vertical(vec![
                Constraint::Length(1),
                Constraint::Fill(1)
            ]).split(area);
    
            (layout[0], layout[1])
        };
    
        let result_line: Option<Line<'_>> = self.runner.run_result()
            .map(|result| result.into());
    
        let result_line_width = result_line.as_ref().map_or_default(|line| line.width());
    
        let (tab_area, result_area) = {
            let layout = Layout::horizontal(vec![
                Constraint::Fill(1),
                Constraint::Length(result_line_width as u16),
                Constraint::Length(1)
            ]).split(area);
    
            (layout[0], layout[1])
        };
    
        frame.render_widget(self.main_view_tabs(), tab_area);
    
        if let Some(line) = result_line {
            frame.render_widget(line, result_area);
        }
    
        let block_style = match self.focused_element {
            AppElement::MainView => Style::new().yellow(),
            _ => Style::new().white()
        };
    
        let main_block = Block::bordered().style(block_style);
        let view_inner = main_block.inner(view_area);
        frame.render_widget(main_block, view_area);
    
        match self.active_tab {
            MainViewTab::InputView => self.main_view_input(frame, view_inner),
            MainViewTab::ParserView => self.main_view_parser(frame, view_inner),
            MainViewTab::RunnerView => self.main_view_runner(frame, view_inner)
        }
    }
    
    fn main_view_tabs(&self) -> Tabs<'_> {
        let highlight_style = match self.focused_element {
            AppElement::MainTabSelector => Style::new().yellow(),
            _ => Style::new().white()
        };
    
        let selected_tab = MainViewTab::iter()
            .position(|tab| tab == self.active_tab)
            .unwrap();
    
        Tabs::new(MainViewTab::iter().map(|tab| format!("[{tab}]")))
            .style(Style::new().gray())
            .highlight_style(highlight_style)
            .select(selected_tab)
    }
    
    fn main_view_input(&mut self, frame: &mut Frame, area: Rect) {
        let example = self.list_state_example.selected()
            .and_then(|index| self.problem.get_examples().nth(index))
            .map(|example| example.example.input());
    
        if example.is_none() {
            self.popup(frame, area, "MISSING EXAMPLE INPUT");
            return;
        }
    
        let example_input= format!("{}", example.unwrap());
        Self::numbered_text_area(frame, area, example_input, &mut self.scroll_input);
    }
    
    fn main_view_parser(&mut self, frame: &mut Frame, area: Rect) {
        let example = self.list_state_example.selected()
            .and_then(|index| self.problem.get_examples().nth(index))
            .map(|example| example.example.input());
    
        if example.is_none() {
            self.popup(frame, area, "MISSING EXAMPLE INPUT");
            return;
        }
    
        let input_result = Input::try_from(example.unwrap().clone());
    
        match input_result {
            Ok(input) => {
                let input_text = format!("{:#?}", input);
                Self::numbered_text_area(frame, area, input_text, &mut self.scroll_parser);
            }
            Err(error) => {
                self.popup(frame, area, "FAILED PARSING INPUT");
            }
        }
    }
    
    fn main_view_runner(&mut self, frame: &mut Frame, area: Rect) {
        match self.runner.clone() {
            RunnerState::Inactive => self.popup(frame, area, "Run Solution [Enter]"),
            RunnerState::Running(start_time,_) => {
                self.popup(
                    frame,
                    area,
                    Line::from(vec![
                        Span::styled("Running... ", Style::default().white()),
                        Span::styled(format!("{:.1}s", start_time.elapsed().as_secs_f32()).as_str(), Style::default().light_blue())
                    ])
                )
            },
            RunnerState::Finished(result) => if let Some(history) = &result.history {
                self.main_view_history(frame, area, history)
            } else {
                let result: &RunResult<Output> = &result;
                let line: Line<'_> = result.into();
                self.popup(frame, area, line)
            }
        }
    }
    
    fn main_view_history(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        log: &HistoryLog
    ) {
        let area = area.outer(Margin {
            horizontal: 1,
            vertical: 1
        });
    
        let block_style = match self.focused_element {
            AppElement::MainView => Style::default().yellow(),
            _ => Style::default().white()
        };
    
        let fields: Vec<_> = log
            .get_unique_fields()
            .map(|field| field.name())
            .collect();
    
        let (field_area, display_area) = {
            let layout = Layout::vertical(vec![
                Constraint::Length(3),
                Constraint::Fill(1)
            ]).spacing(Spacing::Overlap(1)).split(area);
    
            (layout[0], layout[1])
        };
    
        let fields_widget = Tabs::new(fields)
            .block(Block::bordered()
                .border_style(block_style)
                .merge_borders(MergeStrategy::Exact)
            )
            .style(Style::new().gray())
            .highlight_style(block_style)
            .select(self.list_state_history_field.selected());
    
        frame.render_widget(
            fields_widget,
            field_area
        );
    
        let display_block = Block::bordered()
            .border_style(block_style)
            .merge_borders(MergeStrategy::Exact);
        let inner_display_area = display_block.inner(display_area);
    
        frame.render_widget(
            display_block,
            display_area
        );
    
        match self.selected_history_field() {
            Some(field) => {
                self.main_view_history_data(
                    frame,
                    inner_display_area,
                    log,
                    field
                )
            }
            None => {}
        }
    }
    
    fn main_view_history_data(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        log: &HistoryLog,
        field: FieldHandle
    ) {
        let record_count = log.get_value_record_count(&field).unwrap_or_default();

        let render_type = self.list_state_history_data
            .selected()
            .and_then(|n| log.get_value_record(&field, n))
            .map(|record| FieldDataShape::measure_rect(&ExternalTextData::parse(record)));

        let record_range = 0..=record_count.saturating_sub(1);
        let display_area = self.main_view_history_data_select(frame, record_range, area);


        match render_type {
            Some(render_shape) => if render_shape.hint_canvas() {
                self.main_view_history_data_canvas(frame, display_area, log, field, render_shape);
            } else {
                self.main_view_history_data_genericlist(frame, display_area, log, field)
            },
            None => {}
        }
    }
    
    fn main_view_history_data_genericlist(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        log: &HistoryLog,
        field: FieldHandle
    ) {
        let record_count = log.get_value_record_count(&field).unwrap_or_default();
        let centered_index = self.list_state_history_data
            .selected().unwrap_or_default();

        let centered_item = log
            .get_value_record(&field, centered_index)
            .map(ExternalTextData::parse)
            .map(|text| text.style(Style::default().white()));

        let (above_area, centered_area, below_area) = {
            let center_height = centered_item.as_ref()
                .map_or_default(|item| item.height());

            let layout = Layout::vertical(vec![
                Constraint::Fill(1),
                Constraint::Length(center_height as u16),
                Constraint::Fill(1),
            ]).split(area);

            (layout[0], layout[1], layout[2])
        };

        let previous_items = (0..centered_index).rev()
            .filter_map(|i| log.get_value_record(&field, i));
        let next_items = ((centered_index+1)..record_count)
            .filter_map(|i| log.get_value_record(&field, i));

        let previous_items = ExternalTextData::collect_height(previous_items, above_area.height as usize, true)
            .style(Style::default().gray());
        let next_items = ExternalTextData::collect_height(next_items, below_area.height as usize, false)
            .style(Style::default().gray());

        let above_area = {
            let layout = Layout::vertical(vec![
                Constraint::Fill(1),
                Constraint::Length(previous_items.height() as u16),
            ]).split(above_area);

            layout[1]
        };

        frame.render_widget(previous_items, above_area);
        frame.render_widget(next_items, below_area);
        frame.render_widget(centered_item, centered_area);
    }
    
    fn main_view_history_data_canvas(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        log: &HistoryLog,
        field: FieldHandle,
        shape: FieldDataShape
    ) -> Option<()> {
        let selected_index = self.list_state_history_data.selected()?;

        let record_area = area.centered(
            Constraint::Length(shape.size().0 as u16),
            Constraint::Length(shape.size().1 as u16)
        );

        let selected_record = self.diff_visual.visualise(
            |index| log.get_value_record(&field, index).map(ExternalTextData::parse),
            selected_index
        );

        frame.render_widget(
            Paragraph::new(selected_record).scroll((
                self.scroll_canvas.0.get_position() as u16,
                self.scroll_canvas.1.get_position() as u16,
            )),
            record_area
        );

        frame.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight),
            area.inner(Margin {
                vertical: 1,
                horizontal: 0,
            }),
            &mut self.scroll_canvas.0
        );
        frame.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::HorizontalBottom),
            area.inner(Margin {
                vertical: 0,
                horizontal: 1,
            }),
            &mut self.scroll_canvas.1
        );

        Some(())
    }

    fn main_view_history_data_select(
        &mut self,
        frame: &mut Frame,
        select_range: RangeInclusive<usize>,
        area: Rect
    ) -> Rect {
        let area = area.outer(Margin {
            horizontal: 1,
            vertical: 1
        });

        let block_style = match self.focused_element {
            AppElement::MainView => Style::new().yellow(),
            _ => Style::new().white()
        };

        let max_index_width = select_range.end().checked_ilog10().unwrap_or_default() as usize + 1;


        let (select_area, display_area) = {
            let layout = Layout::horizontal(vec![
                Constraint::Length(max_index_width as u16 + 2),
                Constraint::Fill(1)
            ]).split(area);

            (layout[0], layout[1])
        };

        let select_block = Block::bordered()
            .border_style(block_style)
            .merge_borders(MergeStrategy::Exact);
        let select_area_inner = select_block.inner(select_area);
        frame.render_widget(select_block, select_area);

        let select_items: Vec<_> = select_range.clone()
            .map(|i| ListItem::from(format!("{:0max_index_width$}", i)))
            .collect();

        let range_item_height = 2;
        let select_visible_start = self.list_state_history_data.offset();
        let show_range_start = select_visible_start != *select_range.start();

        let select_item_height = if show_range_start {
            select_area_inner.height - range_item_height
        } else {
            select_area_inner.height
        };

        let select_visible_count = select_items.iter()
            .skip(select_visible_start)
            .fold_while((0usize, 0u16), |(count, height), item| {
                let new_height = height + item.height() as u16;
                if new_height <= select_item_height {
                    Continue((count + 1, new_height))
                } else {
                    Done((count, height))
                }
            }).into_inner().0;
        let select_visible_end = (select_visible_start + select_visible_count)
            .saturating_sub(1)
            .min(*select_range.end());
        let show_range_end = select_visible_end != *select_range.end();

        let (range_start_area, select_list_area, range_end_area) = {
            let layout = Layout::vertical(vec![
                Constraint::Length(if show_range_start { range_item_height } else { 0 }),
                Constraint::Fill(1),
                Constraint::Length(if show_range_end { range_item_height } else { 0 }),
            ]).split(select_area_inner);

            (layout[0], layout[1], layout[2])
        };

        if show_range_start {
            frame.render_widget(
                Paragraph::new(vec![
                    Line::from(format!("{:0max_index_width$}", select_range.start()))
                        .style(Style::default().white()),
                    Line::from("·".repeat(range_start_area.width as usize))
                ]).centered(),
                range_start_area
            )
        }

        if show_range_end {
            frame.render_widget(
                Paragraph::new(vec![
                    Line::from("·".repeat(range_end_area.width as usize)),
                    Line::from(format!("{:0max_index_width$}", select_range.end()))
                        .style(Style::default().white())
                ]).centered(),
                range_end_area
            )
        }

        let select_widget = List::new(select_items)
            .style(Style::default().gray())
            .highlight_style(Style::default().white())
            .direction(ListDirection::TopToBottom)
            .scroll_padding(3);

        frame.render_stateful_widget(
            select_widget,
            select_list_area,
            &mut self.list_state_history_data
        );

        display_area.inner(Margin::new(1,1))
    }

    fn numbered_text_area(
        frame: &mut Frame,
        area: Rect,
        text: String,
        scroll_state: &mut (ScrollbarState, ScrollbarState)
    ) {
        let line_count = text.lines().count();
        let count_width = (1+line_count).ilog10().max(2) as usize;
    
        let line_style = Style::default().gray();
        let text_style = Style::default().white();
        let scroll_style = Style::default().white();
    
        let content: Text = ExternalTextData::parse(text.as_str()).style(text_style);
        let lineno_text: Text = (0..content.height())
            .map(|index| {
                Line::from(format!("{:0count_width$}", index + 1),).style(line_style)
            })
            .collect();

        let (number_area, content_area) = {
            let layout = Layout::horizontal(vec![
                Constraint::Length(count_width as u16),
                Constraint::Length(2),
                Constraint::Fill(1)
            ]).split(area);

            (layout[0], layout[2])
        };

        scroll_state.0 = scroll_state.0
            .content_length(content.height())
            .viewport_content_length(content_area.as_size().height as usize);
        scroll_state.1 = scroll_state.1
            .content_length(content.width())
            .viewport_content_length(content_area.as_size().width as usize);

        frame.render_widget(
            Paragraph::new(lineno_text).scroll((
                scroll_state.0.get_position() as u16,
                0,
            )),
            number_area
        );
    
        frame.render_widget(
            Paragraph::new(content).scroll((
                scroll_state.0.get_position() as u16,
                scroll_state.1.get_position() as u16,
            )),
            content_area
        );
    
        frame.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight).style(scroll_style),
            area.inner(Margin::new(0,1)),
            &mut scroll_state.0
        );
        frame.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::HorizontalBottom).style(scroll_style),
            area,
            &mut scroll_state.1
        );
    }
    
    fn popup<'t, T: Into<Text<'t>>>(&self, frame: &mut Frame, area: Rect, text: T) {
        let area = area.centered(
            Constraint::Percentage(20),
            Constraint::Length(3), // top and bottom border + content
        );
        let popup = Paragraph::new(text).centered().block(Block::bordered());
        frame.render_widget(Clear, area);
        frame.render_widget(popup, area);
    }
}