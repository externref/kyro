use crate::{
    diagnostics,
    interpreter::{
        function::{Upvalue, UpvalueRef},
        gc::Visit,
        interpreter::{Frame, Handler, Interpreter, MAX_NATIVE_DEPTH},
        runtime_error::RuntimeError,
        value::Value,
    },
    parser::tokens::Token,
};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    future::Future,
    rc::Rc,
    sync::mpsc::{Receiver, Sender, channel},
};
use tokio::{runtime::Runtime, task::AbortHandle};

const MAX_UNFINISHED: usize = 100_000;

type Result<T, E = RuntimeError> = std::result::Result<T, E>;

pub type Outcome = Result<Box<dyn FnOnce() -> Value + Send>, (&'static str, String)>;

pub struct Context {
    pub stack: Vec<Value>,
    pub frame: Frame,
    pub frames: Vec<Frame>,
    pub handlers: Vec<Handler>,
    pub open_upvalues: Vec<(usize, UpvalueRef)>,
}

pub struct Task {
    pub name: String,
    token: Token,
    state: RefCell<State>,
    waiters: RefCell<Vec<Rc<Task>>>,
    is_awaited: Cell<bool>,
    is_blocking: Cell<bool>,
    is_function: bool,
}

enum State {
    Suspended(Box<Context>, Option<Rc<Task>>),
    Running,
    Outside(u64, AbortHandle),
    Group(Group),
    Done(Result<Value>),
}

struct Group {
    kind: GroupKind,
    tasks: Vec<Rc<Task>>,
    remaining: usize,
}

#[derive(Clone, Copy)]
pub enum GroupKind {
    All,
    Race,
    Timeout(f64),
}

impl Task {
    pub fn is_done(&self) -> bool {
        matches!(*self.state.borrow(), State::Done(_))
    }

    pub fn result(&self) -> Option<Result<Value>> {
        match &*self.state.borrow() {
            State::Done(result) => {
                self.is_awaited.set(true);
                Some(result.clone())
            }
            _ => None,
        }
    }

    pub fn trace(&self, visit: &mut Visit) {
        if let Ok(State::Done(result)) = self.state.try_borrow().as_deref() {
            match result {
                Ok(value) => value.trace(visit),
                Err(error) => error.value.trace(visit),
            }
        }
    }

    fn add_waiter(&self, waiter: &Rc<Task>) {
        self.is_awaited.set(true);
        self.waiters.borrow_mut().push(waiter.clone());
    }

    fn remove_waiter(&self, waiter: &Rc<Task>) -> bool {
        let mut waiters = self.waiters.borrow_mut();
        waiters.retain(|other| !Rc::ptr_eq(other, waiter));
        waiters.is_empty() && !self.is_blocking.get()
    }

    fn start(&self) -> Option<(Box<Context>, Option<Rc<Task>>)> {
        let mut state = self.state.borrow_mut();
        match std::mem::replace(&mut *state, State::Running) {
            State::Suspended(context, awaited) => Some((context, awaited)),
            other => {
                *state = other;
                None
            }
        }
    }
}

pub struct EventLoop {
    ready: VecDeque<Rc<Task>>,
    outside: HashMap<u64, Rc<Task>>,
    next_id: u64,
    runtime: Option<Runtime>,
    sender: Sender<(u64, Outcome)>,
    receiver: Receiver<(u64, Outcome)>,
    failed: Vec<Rc<Task>>,
    unfinished: usize,
    had_error: bool,
}

impl EventLoop {
    pub fn new() -> Self {
        let (sender, receiver) = channel();
        Self {
            ready: VecDeque::new(),
            outside: HashMap::new(),
            next_id: 0,
            runtime: None,
            sender,
            receiver,
            failed: Vec::new(),
            unfinished: 0,
            had_error: false,
        }
    }
}

impl Drop for EventLoop {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

impl Interpreter {
    fn add_task(&mut self, name: &str, state: State) -> Rc<Task> {
        let is_function = matches!(state, State::Suspended(..));
        Rc::new(Task {
            name: name.to_string(),
            token: self.current_token(),
            state: RefCell::new(state),
            waiters: RefCell::default(),
            is_awaited: Cell::new(false),
            is_blocking: Cell::new(false),
            is_function,
        })
    }

    pub fn spawn_function(&mut self, name: &str, context: Context) -> Result<Rc<Task>> {
        if self.event_loop.unfinished >= MAX_UNFINISHED {
            return Err(self.error("Exception", "Too many unfinished tasks."));
        }
        self.event_loop.unfinished += 1;
        let task = self.add_task(name, State::Suspended(Box::new(context), None));
        self.event_loop.ready.push_back(task.clone());
        Ok(task)
    }

    pub fn spawn_outside(
        &mut self,
        name: &str,
        work: impl Future<Output = Outcome> + Send + 'static,
    ) -> Result<Rc<Task>> {
        if self.event_loop.runtime.is_none() {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build();
            match runtime {
                Ok(runtime) => self.event_loop.runtime = Some(runtime),
                Err(e) => {
                    let message = format!("Failed to start the event loop: {e}");
                    return Err(self.error("Exception", &message));
                }
            }
        }
        let runtime = self.event_loop.runtime.as_ref().expect("a runtime");

        let id = self.event_loop.next_id;
        self.event_loop.next_id += 1;
        let sender = self.event_loop.sender.clone();
        let handle = runtime.spawn(async move {
            let _ = sender.send((id, work.await));
        });
        let task = self.add_task(name, State::Outside(id, handle.abort_handle()));
        self.event_loop.outside.insert(id, task.clone());
        Ok(task)
    }

    pub fn spawn_group(&mut self, name: &str, kind: GroupKind, tasks: Vec<Rc<Task>>) -> Rc<Task> {
        let group = self.add_task(
            name,
            State::Group(Group {
                kind,
                remaining: tasks.len(),
                tasks: tasks.clone(),
            }),
        );
        if tasks.is_empty() {
            self.finish(&group, Ok(Value::list(Vec::new())));
        }
        let (done, others): (Vec<_>, Vec<_>) = tasks.into_iter().partition(|t| t.is_done());
        for task in others {
            task.add_waiter(&group);
        }
        for task in done {
            self.advance_group(&group, &task);
        }
        group
    }

    fn finish(&mut self, task: &Rc<Task>, result: Result<Value>) {
        if result.is_err() && !task.is_awaited.get() {
            self.event_loop.failed.push(task.clone());
        }
        if task.is_function {
            self.event_loop.unfinished -= 1;
        }
        *task.state.borrow_mut() = State::Done(result);

        for waiter in task.waiters.take() {
            if waiter.is_function {
                self.event_loop.ready.push_back(waiter);
            } else {
                self.advance_group(&waiter, task);
            }
        }
    }

    fn advance_group(&mut self, group: &Rc<Task>, done: &Rc<Task>) {
        let Some(result) = done.result() else { return };
        let (kind, tasks) = {
            let mut state = group.state.borrow_mut();
            let State::Group(members) = &mut *state else {
                return;
            };
            members.remaining -= 1;
            if matches!(members.kind, GroupKind::All) && result.is_ok() && members.remaining > 0 {
                return;
            }
            (members.kind, std::mem::take(&mut members.tasks))
        };

        let result = match (kind, result) {
            (GroupKind::All, Ok(_)) => tasks
                .iter()
                .filter_map(|task| task.result())
                .collect::<Result<Vec<_>>>()
                .map(Value::list),
            (GroupKind::Timeout(ms), _) if Rc::ptr_eq(done, &tasks[1]) => {
                let message = format!("Timed out after {ms} ms.");
                Err(self.raise_error("TimeoutError", &message, group.token.clone()))
            }
            (_, result) => result,
        };
        self.finish(group, result);
        self.release(group, tasks);
    }

    fn release(&mut self, waiter: &Rc<Task>, tasks: Vec<Rc<Task>>) {
        for task in tasks {
            if task.remove_waiter(waiter) {
                self.cancel(&task);
            }
        }
    }

    pub fn cancel(&mut self, task: &Rc<Task>) -> bool {
        let mut cancelled = false;
        let mut queue = vec![task.clone()];
        while let Some(task) = queue.pop() {
            let state = std::mem::replace(&mut *task.state.borrow_mut(), State::Running);
            let children = match state {
                State::Running | State::Done(_) => {
                    *task.state.borrow_mut() = state;
                    continue;
                }
                State::Suspended(_, awaited) => awaited.into_iter().collect(),
                State::Outside(id, handle) => {
                    handle.abort();
                    self.event_loop.outside.remove(&id);
                    Vec::new()
                }
                State::Group(group) => group.tasks,
            };
            for child in children {
                if child.remove_waiter(&task) {
                    queue.push(child);
                }
            }

            cancelled = true;
            task.is_awaited.set(true);
            let message = format!("Task '{}' was cancelled.", task.name);
            let error = self.raise_error("CancelledError", &message, task.token.clone());
            self.finish(&task, Err(error));
        }
        cancelled
    }

    pub fn block_on(&mut self, task: &Rc<Task>) -> Result<Value> {
        if self.native_depth >= MAX_NATIVE_DEPTH {
            return Err(self.recursion_error());
        }
        task.is_awaited.set(true);
        let was_blocking = task.is_blocking.replace(true);

        let mut context = self.idle_context();
        self.switch(&mut context);
        self.native_depth += 1;
        self.run_tasks(Some(task));
        self.native_depth -= 1;
        self.switch(&mut context);

        task.is_blocking.set(was_blocking);
        task.result().unwrap_or_else(|| {
            let message = format!(
                "Task '{}' can never finish, because no task is left to continue it.",
                task.name
            );
            Err(self.error("Exception", &message))
        })
    }

    pub fn finish_tasks(&mut self) -> bool {
        self.run_tasks(None);
        for task in std::mem::take(&mut self.event_loop.failed) {
            self.report_failure(&task);
        }
        if self.event_loop.unfinished > 0 {
            let error = self.raise_error(
                "Exception",
                "Some tasks can never finish, because they wait for each other.",
                Token::unknown(),
            );
            diagnostics::report_uncaught(self, &error);
            self.event_loop.unfinished = 0;
            self.event_loop.had_error = true;
        }
        std::mem::take(&mut self.event_loop.had_error)
    }

    fn run_tasks(&mut self, until: Option<&Rc<Task>>) {
        while !until.is_some_and(|task| task.is_done()) {
            while let Ok((id, outcome)) = self.event_loop.receiver.try_recv() {
                self.finish_outside(id, outcome);
            }
            self.report_lost_failures();

            if let Some(task) = self.event_loop.ready.pop_front() {
                self.resume(&task);
            } else if until.is_some_and(|task| task.is_done()) || self.event_loop.outside.is_empty()
            {
                return;
            } else if let Ok((id, outcome)) = self.event_loop.receiver.recv() {
                self.finish_outside(id, outcome);
            }
        }
    }

    fn finish_outside(&mut self, id: u64, outcome: Outcome) {
        if let Some(task) = self.event_loop.outside.remove(&id) {
            let result = match outcome {
                Ok(make_value) => Ok(make_value()),
                Err((class, message)) => Err(self.raise_error(class, &message, task.token.clone())),
            };
            self.finish(&task, result);
        }
    }

    fn resume(&mut self, task: &Rc<Task>) {
        let Some((mut context, awaited)) = task.start() else {
            return;
        };
        self.switch(&mut context);
        let resumed = match awaited.and_then(|awaited| awaited.result()) {
            Some(Ok(value)) => {
                self.stack.push(value);
                Ok(())
            }
            Some(Err(error)) => self.unwind(error, 0),
            None => Ok(()),
        };
        let result = resumed.and_then(|()| self.run(0));
        let awaiting = self.awaiting.take();
        self.switch(&mut context);

        match awaiting {
            Some(awaited) => {
                awaited.add_waiter(task);
                *task.state.borrow_mut() = State::Suspended(context, Some(awaited));
            }
            None => self.finish(task, result),
        }
    }

    fn switch(&mut self, context: &mut Context) {
        for (index, upvalue) in &self.open_upvalues {
            let value = std::mem::replace(&mut self.stack[*index], Value::Nil);
            *upvalue.borrow_mut() = Upvalue::Closed(value);
        }

        std::mem::swap(&mut self.stack, &mut context.stack);
        std::mem::swap(&mut self.frame, &mut context.frame);
        std::mem::swap(&mut self.frames, &mut context.frames);
        std::mem::swap(&mut self.handlers, &mut context.handlers);
        std::mem::swap(&mut self.open_upvalues, &mut context.open_upvalues);

        for (index, upvalue) in &self.open_upvalues {
            if let Upvalue::Closed(value) = upvalue.replace(Upvalue::Open(*index)) {
                self.stack[*index] = value;
            }
        }
    }

    fn idle_context(&self) -> Context {
        Context {
            stack: Vec::new(),
            frame: Frame::idle(self.builtins.clone()),
            frames: Vec::new(),
            handlers: Vec::new(),
            open_upvalues: Vec::new(),
        }
    }

    fn report_lost_failures(&mut self) {
        let failed = std::mem::take(&mut self.event_loop.failed);
        for task in failed {
            if task.is_awaited.get() {
                continue;
            }
            if Rc::strong_count(&task) == 1 {
                self.report_failure(&task);
            } else {
                self.event_loop.failed.push(task);
            }
        }
    }

    fn report_failure(&mut self, task: &Task) {
        if task.is_awaited.get() {
            return;
        }
        if let Some(Err(error)) = task.result() {
            diagnostics::report_uncaught(self, &error);
            self.event_loop.had_error = true;
        }
    }
}
