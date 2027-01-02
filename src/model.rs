use crossterm::event;
use crossterm::event::KeyCode;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use ratatui_textarea::TextArea;
use serde::{Deserialize, Serialize};

use crate::random::guid;
use crate::storage::load_work_queue;
use crate::storage::save_work_queue;

use chrono::{DateTime, TimeDelta, Utc};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub enum WorkItemState {
    Edit,
    Hold,
    Ready,
    Not,
    Completed,
    Error,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct WorkItemEvent {
    time: DateTime<Utc>,
    kind: WorkItemEventType,
}

impl WorkItemEvent {
    fn spawn(kind: WorkItemEventType) -> WorkItemEvent {
        return WorkItemEvent { time: Utc::now(), kind: kind };
    }

    fn created() -> WorkItemEvent {
        Self::spawn(WorkItemEventType::Created)
    }

    fn completed() -> WorkItemEvent {
        Self::spawn(WorkItemEventType::Completed)
    }

    fn focus_started() -> WorkItemEvent {
        Self::spawn(WorkItemEventType::FocusStarted)
    }

    fn focus_stopped() -> WorkItemEvent {
        Self::spawn(WorkItemEventType::FocusStopped)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub enum WorkItemEventType {
    Created,
    Completed,
    FocusStarted,
    FocusStopped,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct WorkItemUpdate {
    // Work Item Identifier
    pub wid: String,

    // Work Item State
    pub state: WorkItemState,

    // Details
    pub brief: String,

    // Tags
    pub tags: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct WorkItem {
    // Work Item Identifier
    pub wid: String,

    // Work Item State
    pub state: WorkItemState,

    // Details
    pub brief: String,

    // Tags
    pub tags: String,

    // Event history
    pub hist: Vec<WorkItemEvent>,

    // Order
    pub order: Option<u32>,
}

impl WorkItem {
    pub fn not_found() -> WorkItem {
        return WorkItem {
            wid: "NOT FOUND".to_string(),
            state: WorkItemState::Error,
            brief: "NOT FOUND".to_string(),
            tags: "errors".to_string(),
            hist: Vec::new(),
            order: None,
        };
    }

    fn brief_lines(&self) -> Vec<String> {
        return self.brief.split("\n").map(String::from).collect();
    }
}

pub type WorkQueue = Rc<RefCell<Vec<WorkItem>>>;

pub enum Schedulers {
    /* TODO: Use when schedule switching is implemented
     * FIFO,
     */
    CFS,
}

pub struct Scheduler {
    kind: Schedulers,
}

impl Scheduler {
    pub fn default() -> Scheduler {
        return Scheduler { kind: Schedulers::CFS };
    }

    pub fn get_sorted_bq(wq: &WorkQueue) -> Vec<WorkItem> {
        let mut bq = wq.borrow().clone();
        bq.sort_by_key(|wi| wi.order);
        let filtered = bq
            .into_iter()
            .filter(|wi| {
                wi.state == WorkItemState::Hold
                    || wi.state == WorkItemState::Ready
            })
            .collect::<Vec<_>>();
        return filtered;
    }

    pub fn update_ordering(&self, wq: &WorkQueue) {
        let mut items = wq.borrow_mut();
        let ordering = match self.kind {
            /* TODO: impl schedule switching
             * Schedulers::FIFO => Self::fifo(items.clone()),
             */
            Schedulers::CFS => Self::cfs(items.clone()),
        };
        ordering.into_iter().for_each(|(wid, order)| {
            items.iter_mut().for_each(|wi| {
                if wi.wid == wid {
                    wi.order = Some(order)
                }
            });
        });
    }

    fn get_next_ready(wq: &WorkQueue) -> Option<String> {
        let wq = wq.borrow_mut();
        let mut wid = None;
        wq.clone().into_iter().for_each(|wi| {
            if wi.state == WorkItemState::Ready && wid.is_none() {
                wid = Some(wi.wid)
            }
        });
        return wid;
    }

    fn get_items_by_states(
        items: Vec<WorkItem>,
        states: Vec<WorkItemState>,
    ) -> Vec<WorkItem> {
        let wis = items
            .clone()
            .into_iter()
            .filter(|wi| states.contains(&wi.state))
            .collect::<Vec<_>>();
        return wis;
    }

    fn cfs(items: Vec<WorkItem>) -> Vec<(String, u32)> {
        let ready = Self::get_items_by_states(
            items,
            vec![WorkItemState::Ready, WorkItemState::Hold],
        );
        let mut ordering = ready
            .into_iter()
            .map(|wi| {
                let mut acc = TimeDelta::seconds(0);
                let mut focus_start = None;
                wi.hist.into_iter().for_each(|e| match e.kind {
                    WorkItemEventType::FocusStarted => {
                        if focus_start.is_none() {
                            focus_start = Some(e.time)
                        }
                    }
                    WorkItemEventType::FocusStopped => {
                        let mut acc_updated = false;
                        if let Some(t0) = focus_start {
                            acc += e.time - t0;
                            acc_updated = true;
                        }
                        if acc_updated {
                            focus_start = None;
                        }
                    }
                    _ => (),
                });
                if wi.state == WorkItemState::Hold {
                    acc = TimeDelta::MAX;
                }
                (wi.wid, acc.as_seconds_f32() as u32)
            })
            .collect::<Vec<_>>();
        ordering.sort_by(|a, b| a.1.cmp(&b.1));
        return ordering;
    }
    /* TODO: Use for schedule switching
    fn fifo(items: Vec<WorkItem>) -> Vec<(String, u32)> {
        let ready = Self::get_items_by_states(
            items,
            vec![WorkItemState::Ready, WorkItemState::Hold],
        );
        let mut ordering = ready
            .into_iter()
            .map(|wi| {
                let creation_times = wi
                    .hist
                    .into_iter()
                    .filter(|e| e.kind == WorkItemEventType::Created)
                    .collect::<Vec<_>>();
                let creation_time: u32 = creation_times[0]
                    .time
                    .timestamp()
                    .try_into()
                    .expect("Failed to convert timestamp");
                (wi.wid, creation_time)
            })
            .collect::<Vec<_>>();
        ordering.sort_by(|a, b| a.1.cmp(&b.1));
        return ordering;
    }
    */
}

pub struct Model {
    // Work queue
    pub wq: WorkQueue,

    // UI
    pub ui: UIState,

    // Scheduler
    pub scheduler: Scheduler,
}

impl Model {
    pub fn init() -> Model {
        let mut m = Model {
            wq: Rc::new(RefCell::new(Vec::new())),
            ui: UIState { terminate: false, history: Vec::new() },
            scheduler: Scheduler::default(),
        };
        m.try_load();
        m.ui.history.push(Pages::Overview(OverviewPageState {
            wq: m.wq.clone(),
            wq_table_idx: Some(0),
            show_brief: false,
            preview_bq: true,
            show_tag_nav: false,
            tag_nav_idx: 0,
        }));
        return m;
    }

    pub fn update_state(
        &mut self,
        events: Vec<StateChanges>,
    ) -> Option<Vec<StateChanges>> {
        let mut new_events = Vec::new();
        events.into_iter().for_each(|event| match event {
            StateChanges::GoBack => {
                self.ui.go_back();
            }
            StateChanges::Save => {
                let _ = self.save();
            }
            StateChanges::Terminate => {
                self.ui.terminate();
            }
            StateChanges::FlipWorkItemStateReadyOrHold(id) => {
                let mut wq = self.wq.borrow_mut();
                wq.iter_mut().for_each(|wi| {
                    if wi.wid == *id {
                        match wi.state {
                            WorkItemState::Ready => {
                                wi.state = WorkItemState::Not
                            }
                            WorkItemState::Not => {
                                wi.state = WorkItemState::Ready
                            }
                            _ => (),
                        }
                    }
                });
            }
            StateChanges::NewWorkItem(tags) => {
                let id = guid();
                let new_item = WorkItem {
                    wid: id.clone(),
                    state: WorkItemState::Ready,
                    brief: "".to_string(),
                    tags: tags,
                    hist: vec![WorkItemEvent::created()],
                    order: None,
                };
                self.wq.borrow_mut().push(new_item.clone());
                new_events.push(StateChanges::EditWorkItem(new_item));
            }
            StateChanges::EditWorkItem(wi) => {
                let item = self.get_work_item_by_wid(wi.wid.clone());
                self.ui.goto_page(Pages::Edit(EditPageState {
                    field: EditPageFields::Brief,
                    mode: UserMode::Typing,
                    wid: wi.wid.clone(),
                    state: wi.state.clone(),
                    brief: TextArea::new(
                        item.brief.split("\n").map(String::from).collect(),
                    ),
                    tags: TextArea::new(
                        item.tags.split("\n").map(String::from).collect(),
                    ),
                }));
            }
            StateChanges::UpdateWorkItem(new_wi) => {
                let mut wq = self.wq.borrow_mut();
                wq.iter_mut().for_each(|wi| {
                    if wi.wid == new_wi.wid {
                        wi.brief = new_wi.brief.clone();
                        wi.state = new_wi.state.clone();
                        wi.tags = new_wi.tags.clone();
                    }
                });
                new_events.push(StateChanges::UpdateBQ);
                new_events.push(StateChanges::Save);
            }
            StateChanges::CompleteWorkItem(wid) => {
                let mut wq = self.wq.borrow_mut();
                wq.iter_mut().for_each(|wi| {
                    if wi.wid == wid {
                        wi.state = WorkItemState::Completed;
                        wi.hist.push(WorkItemEvent::completed());
                    }
                });
                new_events.push(StateChanges::UpdateBQ);
                new_events.push(StateChanges::Save);
            }
            StateChanges::DeleteWorkItem(wid) => {
                self.wq.borrow_mut().retain(|wi| wi.wid != wid);
            }
            StateChanges::EnterBurstMode => {
                self.ui.goto_page(Pages::Burst(BurstPageState {
                    table_idx: Some(0),
                    wq: self.wq.clone(),
                    brief: TextArea::new(vec![]),
                }));
            }
            StateChanges::UpdateBQ => {
                self.reflect_bq();
            }
            StateChanges::FocusStarted(wid) => {
                {
                    let mut wq = self.wq.borrow_mut();
                    wq.iter_mut().for_each(|wi| {
                        if wi.wid == wid {
                            wi.hist.push(WorkItemEvent::focus_started())
                        }
                    });
                }
                let item = self.get_work_item_by_wid(wid.clone());
                self.ui.goto_page(Pages::Focus(FocusPageState {
                    field: FocusPageFields::Brief,
                    mode: UserMode::Navigating,
                    wid: item.wid.clone(),
                    state: item.state.clone(),
                    brief: TextArea::new(
                        item.brief.split("\n").map(String::from).collect(),
                    ),
                    tags: TextArea::new(
                        item.tags.split("\n").map(String::from).collect(),
                    ),
                }));
            }
            StateChanges::FlipReadyHold(wid) => {
                let mut wq = self.wq.borrow_mut();
                wq.iter_mut().for_each(|wi| {
                    if wi.wid == wid {
                        match wi.state {
                            WorkItemState::Ready => {
                                wi.state = WorkItemState::Hold
                            }
                            WorkItemState::Hold => {
                                wi.state = WorkItemState::Ready
                            }
                            _ => (),
                        }
                    }
                });
            }
            StateChanges::FlipAllHoldReady => {
                let mut wq = self.wq.borrow_mut();
                wq.iter_mut().for_each(|wi| match wi.state {
                    WorkItemState::Hold => wi.state = WorkItemState::Ready,
                    _ => (),
                });
            }
            StateChanges::FocusStopped(wid) => {
                let mut wq = self.wq.borrow_mut();
                wq.iter_mut().for_each(|wi| {
                    if wi.wid == wid {
                        wi.hist.push(WorkItemEvent::focus_stopped());
                    }
                });
            }
            StateChanges::FocusNext => {
                let next = Scheduler::get_next_ready(&self.wq);
                if let Some(wid) = next {
                    new_events.push(StateChanges::FocusStarted(wid));
                }
            }
            StateChanges::GoToAnalytics => {
                self.ui.goto_page(Pages::Analytics(AnalyticsPageState {
                    wq: self.wq.clone(),
                    wq_table_idx: Some(0),
                    show_brief: false,
                    preview_bq: true,
                    show_tag_nav: false,
                    tag_nav_idx: 0,
                }));
            }
        });
        if new_events.len() == 0 {
            return None;
        } else {
            return Some(new_events);
        }
    }

    pub fn reflect_bq(&mut self) {
        self.scheduler.update_ordering(&self.wq)
    }

    pub fn get_work_item_by_wid(&self, wid: String) -> WorkItem {
        let wq = self.wq.borrow();
        let matches_on_id =
            wq.iter().filter(|wi| wi.wid == wid).collect::<Vec<_>>();

        let item: WorkItem = match matches_on_id.first() {
            Some(wi) => (*wi).clone(),
            None => WorkItem::not_found(),
        };
        return item;
    }

    pub fn save(&self) -> color_eyre::Result<()> {
        save_work_queue(self.wq.borrow().to_vec())
    }

    pub fn try_load(&mut self) {
        if let Ok(wq) = load_work_queue() {
            *self.wq.borrow_mut() = wq;
            self.reflect_bq();
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum StateChanges {
    FlipWorkItemStateReadyOrHold(String),
    NewWorkItem(String),
    EditWorkItem(WorkItem),
    UpdateWorkItem(WorkItemUpdate),
    DeleteWorkItem(String),
    CompleteWorkItem(String),
    Terminate,
    Save,
    GoBack,
    EnterBurstMode,
    UpdateBQ,
    FocusStarted(String),
    FocusStopped(String),
    FocusNext,
    FlipReadyHold(String),
    FlipAllHoldReady,
    GoToAnalytics,
}

#[derive(Debug, Clone)]
pub enum Pages {
    Overview(OverviewPageState),
    Edit(EditPageState),
    Burst(BurstPageState),
    Focus(FocusPageState),
    Analytics(AnalyticsPageState),
}

pub struct UIState {
    pub history: Vec<Pages>,
    pub terminate: bool,
}

impl UIState {
    pub fn current_page(&mut self) -> Option<&mut Pages> {
        self.history.last_mut()
    }

    pub fn goto_page(&mut self, page: Pages) {
        self.history.push(page);
    }

    pub fn go_back(&mut self) {
        self.history.pop();
    }

    pub fn terminate(&mut self) {
        self.terminate = true;
    }

    pub fn handle_key(
        &mut self,
        event: event::KeyEvent,
    ) -> Option<Vec<StateChanges>> {
        if let Some(page) = self.current_page() {
            match page {
                Pages::Overview(state) => {
                    return state.handle_key(event);
                }
                Pages::Edit(state) => {
                    return state.handle_key(event);
                }
                Pages::Burst(state) => {
                    return state.handle_key(event);
                }
                Pages::Focus(state) => {
                    return state.handle_key(event);
                }
                Pages::Analytics(state) => {
                    return state.handle_key(event);
                }
            }
        };
        None
    }
}

#[derive(Clone, Debug)]
pub struct OverviewPageState {
    pub wq_table_idx: Option<usize>,
    pub wq: WorkQueue,
    pub show_brief: bool,
    pub preview_bq: bool,
    pub show_tag_nav: bool,
    pub tag_nav_idx: usize,
}

impl OverviewPageState {
    pub fn handle_key(
        &mut self,
        key: event::KeyEvent,
    ) -> Option<Vec<StateChanges>> {
        match key.code {
            KeyCode::Char('a') => Some(vec![StateChanges::GoToAnalytics]),
            KeyCode::Char('j') => self.move_selection_down(),
            KeyCode::Char('k') => self.move_selection_up(),
            KeyCode::Char('s') => self.yield_flip_burst_or_pending(),
            KeyCode::Char('e') => self.yield_edit_item(),
            KeyCode::Char('n') => self.yield_new_item(),
            KeyCode::Char('d') => self.yield_delete_item(),
            KeyCode::Char('x') => self.yield_complete_item(),
            KeyCode::Enter => Some(vec![StateChanges::EnterBurstMode]),
            KeyCode::Char('p') => self.toggle_show_brief(),
            KeyCode::Char('b') => self.toggle_preview_bq(),
            KeyCode::Char('t') => self.toggle_tag_nav(),
            KeyCode::Char('h') => self.decr_tag_nav_idx(),
            KeyCode::Char('l') => self.incr_tag_nav_idx(),
            KeyCode::Esc => Some(vec![StateChanges::Terminate]),
            _ => None,
        }
    }

    fn toggle_tag_nav(&mut self) -> Option<Vec<StateChanges>> {
        self.show_tag_nav = !self.show_tag_nav;
        if self.show_tag_nav {
            self.tag_nav_idx = 0;
        }
        None
    }

    fn toggle_show_brief(&mut self) -> Option<Vec<StateChanges>> {
        self.show_brief = !self.show_brief;
        None
    }

    fn toggle_preview_bq(&mut self) -> Option<Vec<StateChanges>> {
        self.preview_bq = !self.preview_bq;
        None
    }

    fn move_selection_down(&mut self) -> Option<Vec<StateChanges>> {
        if let Some(n) = self.wq_table_idx {
            let wq = self.wq.borrow();
            let n_items = wq.len();
            if n < n_items - 1 {
                self.wq_table_idx = Some(n + 1)
            }
        };
        None
    }

    fn move_selection_up(&mut self) -> Option<Vec<StateChanges>> {
        if let Some(n) = self.wq_table_idx {
            if n != 0 {
                self.wq_table_idx = Some(n - 1)
            }
        };
        None
    }

    fn reset_wq_selection(&mut self) -> Option<Vec<StateChanges>> {
        if let Some(_) = self.wq_table_idx {
            self.wq_table_idx = Some(0)
        };
        None
    }

    fn decr_tag_nav_idx(&mut self) -> Option<Vec<StateChanges>> {
        if self.tag_nav_idx != 0 {
            self.tag_nav_idx -= 1;
        } else {
            self.tag_nav_idx = self.get_tags().len() - 1;
        }
        self.reset_wq_selection()
    }

    fn incr_tag_nav_idx(&mut self) -> Option<Vec<StateChanges>> {
        if self.tag_nav_idx == self.get_tags().len() - 1 {
            self.tag_nav_idx = 0;
        } else {
            self.tag_nav_idx += 1;
        }
        self.reset_wq_selection()
    }

    pub fn get_tags(&self) -> Vec<String> {
        let mut tags: Vec<_> = self
            .wq
            .borrow()
            .clone()
            .into_iter()
            .filter(|wi| wi.tags != "".to_string())
            .collect::<Vec<_>>()
            .into_iter()
            .flat_map(|wi| {
                wi.tags
                    .split(",")
                    .map(|tag| tag.trim().to_owned())
                    .collect::<Vec<String>>()
            })
            .collect::<HashSet<String>>()
            .into_iter()
            .collect::<Vec<_>>();
        tags.sort();
        return tags;
    }

    fn yield_flip_burst_or_pending(&self) -> Option<Vec<StateChanges>> {
        match self.get_selected_item() {
            Some(wi) => {
                return Some(vec![
                    StateChanges::FlipWorkItemStateReadyOrHold(wi.wid.clone()),
                    StateChanges::UpdateBQ,
                    StateChanges::Save,
                ]);
            }
            None => return None,
        }
    }

    fn yield_edit_item(&self) -> Option<Vec<StateChanges>> {
        match self.get_selected_item() {
            Some(wi) => {
                return Some(vec![StateChanges::EditWorkItem(wi.clone())]);
            }
            None => return None,
        }
    }

    fn yield_new_item(&self) -> Option<Vec<StateChanges>> {
        let tags = self.get_tags();
        let mut tag = "".to_string();
        if tags.len() > 0 && self.show_tag_nav {
            tag = tags[self.tag_nav_idx].clone();
        }
        Some(vec![StateChanges::NewWorkItem(tag.to_string())])
    }

    fn yield_delete_item(&self) -> Option<Vec<StateChanges>> {
        match self.get_selected_item() {
            Some(wi) => {
                return Some(vec![
                    StateChanges::DeleteWorkItem(wi.wid.clone()),
                    StateChanges::UpdateBQ,
                    StateChanges::Save,
                ]);
            }
            None => return None,
        }
    }

    fn yield_complete_item(&self) -> Option<Vec<StateChanges>> {
        match self.get_selected_item() {
            Some(wi) => {
                return Some(vec![
                    StateChanges::CompleteWorkItem(wi.wid.clone()),
                    StateChanges::UpdateBQ,
                    StateChanges::Save,
                ]);
            }
            None => return None,
        }
    }

    fn get_selected_item(&self) -> Option<WorkItem> {
        if let Some(idx) = self.wq_table_idx {
            let wq = self.wq.borrow();
            if idx < wq.len() {
                let item = wq[idx].clone();
                return Some(item);
            }
        }
        None
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum UserMode {
    Typing,
    Navigating,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EditPageFields {
    //Task,
    Brief,
    Tags,
}

#[derive(Clone, Debug)]
pub struct EditPageState {
    pub field: EditPageFields,
    pub mode: UserMode,
    pub wid: String,
    pub state: WorkItemState,
    pub brief: TextArea<'static>,
    pub tags: TextArea<'static>,
}

impl EditPageState {
    pub fn handle_key(
        &mut self,
        key: event::KeyEvent,
    ) -> Option<Vec<StateChanges>> {
        match self.mode {
            UserMode::Navigating => match key.code {
                KeyCode::Char('j') => {
                    match self.field {
                        EditPageFields::Tags => {
                            self.field = EditPageFields::Brief
                        }
                        EditPageFields::Brief => {
                            self.field = EditPageFields::Tags
                        }
                    };
                    None
                }
                KeyCode::Char('k') => {
                    match self.field {
                        EditPageFields::Tags => {
                            self.field = EditPageFields::Brief
                        }
                        EditPageFields::Brief => {
                            self.field = EditPageFields::Tags
                        }
                    };
                    None
                }
                KeyCode::Char('x') => None,
                KeyCode::Char('e') => {
                    self.mode = UserMode::Typing;
                    None
                }
                KeyCode::Char('n') => None,
                KeyCode::Esc => Some(vec![StateChanges::GoBack]),
                _ => None,
            },
            UserMode::Typing => match key.code {
                KeyCode::Esc => {
                    self.mode = UserMode::Navigating;
                    Some(vec![StateChanges::UpdateWorkItem(WorkItemUpdate {
                        wid: self.wid.clone(),
                        brief: self.brief.lines().join("\n"),
                        state: self.state.clone(),
                        tags: self.tags.lines().join("\n"),
                    })])
                }
                _ => match self.field {
                    EditPageFields::Tags => {
                        self.tags.input(key);
                        None
                    }
                    EditPageFields::Brief => {
                        self.brief.input(key);
                        None
                    }
                },
            },
        }
    }
}

#[derive(Clone, Debug)]
pub struct BurstPageState {
    pub table_idx: Option<usize>,
    pub wq: WorkQueue,
    pub brief: TextArea<'static>,
}

impl BurstPageState {
    pub fn handle_key(
        &mut self,
        key: event::KeyEvent,
    ) -> Option<Vec<StateChanges>> {
        match key.code {
            KeyCode::Char('j') => self.move_selection_down(),
            KeyCode::Char('k') => self.move_selection_up(),
            KeyCode::Char('s') => self.yield_flip_hold_or_ready(),
            KeyCode::Char('e') => self.yield_edit_item(),
            KeyCode::Char('n') => self.yield_new_item(),
            KeyCode::Char('r') => self.yield_flip_all_hold_ready(),
            KeyCode::Enter => self.yield_focus_item(),
            //KeyCode::Char('d') => self.yield_delete_item(),
            KeyCode::Esc => Some(vec![
                StateChanges::FlipAllHoldReady,
                StateChanges::UpdateBQ,
                StateChanges::GoBack,
                StateChanges::Save,
            ]),
            _ => None,
        }
    }

    fn get_sorted_bq(&self) -> Vec<WorkItem> {
        return Scheduler::get_sorted_bq(&self.wq);
    }

    fn move_selection_down(&mut self) -> Option<Vec<StateChanges>> {
        if let Some(n) = self.table_idx {
            let bq = self.get_sorted_bq();
            let n_items = bq.len();
            if n < n_items - 1 {
                self.table_idx = Some(n + 1)
            }
        };
        if let Some(wi) = self.get_selected_item() {
            self.brief = TextArea::new(wi.brief_lines());
        }
        None
    }

    fn move_selection_up(&mut self) -> Option<Vec<StateChanges>> {
        if let Some(n) = self.table_idx {
            if n != 0 {
                self.table_idx = Some(n - 1)
            }
        };
        if let Some(wi) = self.get_selected_item() {
            self.brief = TextArea::new(wi.brief_lines());
        }
        None
    }

    fn yield_flip_hold_or_ready(&self) -> Option<Vec<StateChanges>> {
        match self.get_selected_item() {
            Some(wi) => {
                return Some(vec![
                    StateChanges::FlipReadyHold(wi.wid.clone()),
                    StateChanges::UpdateBQ,
                    StateChanges::Save,
                ]);
            }
            None => return None,
        }
    }

    fn yield_focus_item(&self) -> Option<Vec<StateChanges>> {
        match self.get_selected_item() {
            Some(wi) => {
                return Some(vec![StateChanges::FocusStarted(wi.wid.clone())]);
            }
            None => return None,
        }
    }

    fn yield_edit_item(&self) -> Option<Vec<StateChanges>> {
        match self.get_selected_item() {
            Some(wi) => {
                return Some(vec![StateChanges::EditWorkItem(wi.clone())]);
            }
            None => return None,
        }
    }

    fn yield_flip_all_hold_ready(&self) -> Option<Vec<StateChanges>> {
        Some(vec![StateChanges::FlipAllHoldReady, StateChanges::Save])
    }

    fn yield_new_item(&self) -> Option<Vec<StateChanges>> {
        Some(vec![StateChanges::NewWorkItem("".to_string())])
    }

    fn get_selected_item(&self) -> Option<WorkItem> {
        if let Some(idx) = self.table_idx {
            let bq = self.get_sorted_bq();
            if idx < bq.len() {
                let wi = bq[idx].clone();
                return Some(wi);
            } else {
                return None;
            }
        }
        None
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum FocusPageFields {
    Brief,
    Tags,
}

#[derive(Clone, Debug)]
pub struct FocusPageState {
    pub field: FocusPageFields,
    pub mode: UserMode,
    pub wid: String,
    pub state: WorkItemState,
    pub brief: TextArea<'static>,
    pub tags: TextArea<'static>,
}

impl FocusPageState {
    pub fn handle_key(
        &mut self,
        key: event::KeyEvent,
    ) -> Option<Vec<StateChanges>> {
        match self.mode {
            UserMode::Navigating => match key.code {
                KeyCode::Char('j') => {
                    match self.field {
                        FocusPageFields::Tags => {
                            self.field = FocusPageFields::Brief
                        }
                        FocusPageFields::Brief => {
                            self.field = FocusPageFields::Tags
                        }
                    };
                    None
                }
                KeyCode::Char('k') => {
                    match self.field {
                        FocusPageFields::Tags => {
                            self.field = FocusPageFields::Brief
                        }
                        FocusPageFields::Brief => {
                            self.field = FocusPageFields::Tags
                        }
                    };
                    None
                }
                KeyCode::Char('x') => None,
                KeyCode::Char('e') => {
                    self.mode = UserMode::Typing;
                    None
                }
                KeyCode::Enter => Some(vec![
                    StateChanges::FocusStopped(self.wid.clone()),
                    StateChanges::FlipReadyHold(self.wid.clone()),
                    StateChanges::GoBack,
                    StateChanges::UpdateBQ,
                    StateChanges::FocusNext,
                    StateChanges::Save,
                ]),
                KeyCode::Esc => Some(vec![
                    StateChanges::FocusStopped(self.wid.clone()),
                    StateChanges::FlipReadyHold(self.wid.clone()),
                    StateChanges::GoBack,
                    StateChanges::UpdateBQ,
                    StateChanges::Save,
                ]),
                _ => None,
            },
            UserMode::Typing => match key.code {
                KeyCode::Esc => {
                    self.mode = UserMode::Navigating;
                    Some(vec![StateChanges::UpdateWorkItem(WorkItemUpdate {
                        wid: self.wid.clone(),
                        brief: self.brief.lines().join("\n"),
                        state: self.state.clone(),
                        tags: self.tags.lines().join("\n"),
                    })])
                }
                _ => match self.field {
                    FocusPageFields::Tags => {
                        self.tags.input(key);
                        None
                    }
                    FocusPageFields::Brief => {
                        self.brief.input(key);
                        None
                    }
                },
            },
        }
    }
}

#[derive(Clone, Debug)]
pub struct AnalyticsPageState {
    pub wq_table_idx: Option<usize>,
    pub wq: WorkQueue,
    pub show_brief: bool,
    pub preview_bq: bool,
    pub show_tag_nav: bool,
    pub tag_nav_idx: usize,
}

impl AnalyticsPageState {
    pub fn handle_key(
        &mut self,
        key: event::KeyEvent,
    ) -> Option<Vec<StateChanges>> {
        match key.code {
            KeyCode::Char('j') => self.move_selection_down(),
            KeyCode::Char('k') => self.move_selection_up(),
            KeyCode::Char('s') => self.yield_flip_burst_or_pending(),
            KeyCode::Char('e') => self.yield_edit_item(),
            KeyCode::Char('n') => self.yield_new_item(),
            KeyCode::Char('d') => self.yield_delete_item(),
            //KeyCode::Enter => Some(vec![StateChanges::EnterBurstMode]),
            KeyCode::Char('p') => self.toggle_show_brief(),
            KeyCode::Char('b') => self.toggle_preview_bq(),
            KeyCode::Char('t') => self.toggle_tag_nav(),
            KeyCode::Char('h') => self.decr_tag_nav_idx(),
            KeyCode::Char('l') => self.incr_tag_nav_idx(),
            KeyCode::Esc => Some(vec![StateChanges::GoBack]),
            _ => None,
        }
    }

    fn toggle_tag_nav(&mut self) -> Option<Vec<StateChanges>> {
        self.show_tag_nav = !self.show_tag_nav;
        if self.show_tag_nav {
            self.tag_nav_idx = 0;
        }
        None
    }

    fn toggle_show_brief(&mut self) -> Option<Vec<StateChanges>> {
        self.show_brief = !self.show_brief;
        None
    }

    fn toggle_preview_bq(&mut self) -> Option<Vec<StateChanges>> {
        self.preview_bq = !self.preview_bq;
        None
    }

    fn move_selection_down(&mut self) -> Option<Vec<StateChanges>> {
        if let Some(n) = self.wq_table_idx {
            let wq = self.wq.borrow();
            let n_items = wq.len();
            if n < n_items - 1 {
                self.wq_table_idx = Some(n + 1)
            }
        };
        None
    }

    fn move_selection_up(&mut self) -> Option<Vec<StateChanges>> {
        if let Some(n) = self.wq_table_idx {
            if n != 0 {
                self.wq_table_idx = Some(n - 1)
            }
        };
        None
    }

    fn reset_wq_selection(&mut self) -> Option<Vec<StateChanges>> {
        if let Some(_) = self.wq_table_idx {
            self.wq_table_idx = Some(0)
        };
        None
    }

    fn decr_tag_nav_idx(&mut self) -> Option<Vec<StateChanges>> {
        if self.tag_nav_idx != 0 {
            self.tag_nav_idx -= 1;
        } else {
            self.tag_nav_idx = self.get_tags().len() - 1;
        }
        self.reset_wq_selection()
    }

    fn incr_tag_nav_idx(&mut self) -> Option<Vec<StateChanges>> {
        if self.tag_nav_idx == self.get_tags().len() - 1 {
            self.tag_nav_idx = 0;
        } else {
            self.tag_nav_idx += 1;
        }
        self.reset_wq_selection()
    }

    pub fn get_tags(&self) -> Vec<String> {
        let mut tags: Vec<_> = self
            .wq
            .borrow()
            .clone()
            .into_iter()
            .filter(|wi| wi.tags != "".to_string())
            .collect::<Vec<_>>()
            .into_iter()
            .flat_map(|wi| {
                wi.tags
                    .split(",")
                    .map(|tag| tag.trim().to_owned())
                    .collect::<Vec<String>>()
            })
            .collect::<HashSet<String>>()
            .into_iter()
            .collect::<Vec<_>>();
        tags.sort();
        return tags;
    }

    fn yield_flip_burst_or_pending(&self) -> Option<Vec<StateChanges>> {
        match self.get_selected_item() {
            Some(wi) => {
                return Some(vec![
                    StateChanges::FlipWorkItemStateReadyOrHold(wi.wid.clone()),
                    StateChanges::UpdateBQ,
                    StateChanges::Save,
                ]);
            }
            None => return None,
        }
    }

    fn yield_edit_item(&self) -> Option<Vec<StateChanges>> {
        match self.get_selected_item() {
            Some(wi) => {
                return Some(vec![StateChanges::EditWorkItem(wi.clone())]);
            }
            None => return None,
        }
    }

    fn yield_new_item(&self) -> Option<Vec<StateChanges>> {
        let tags = self.get_tags();
        let mut tag = "".to_string();
        if tags.len() > 0 && self.show_tag_nav {
            tag = tags[self.tag_nav_idx].clone();
        }
        Some(vec![StateChanges::NewWorkItem(tag.to_string())])
    }

    fn yield_delete_item(&self) -> Option<Vec<StateChanges>> {
        match self.get_selected_item() {
            Some(wi) => {
                return Some(vec![
                    StateChanges::DeleteWorkItem(wi.wid.clone()),
                    StateChanges::UpdateBQ,
                    StateChanges::Save,
                ]);
            }
            None => return None,
        }
    }

    fn get_selected_item(&self) -> Option<WorkItem> {
        if let Some(idx) = self.wq_table_idx {
            let wq = self.wq.borrow();
            if idx < wq.len() {
                let item = wq[idx].clone();
                return Some(item);
            }
        }
        None
    }
}
