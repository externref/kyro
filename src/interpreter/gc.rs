use crate::interpreter::{
    callable::KyroCallable,
    class::KyroClass,
    environment::EnvRef,
    function::{KyroFunction, Upvalue, UpvalueRef},
    instance::KyroInstance,
    task::Task,
    value::{Map, Value},
};
use std::{
    cell::RefCell,
    collections::HashMap,
    hash::{BuildHasherDefault, Hasher},
    rc::{Rc, Weak},
};

const YOUNG_LIMIT: usize = 10_000;

pub enum Node {
    List(Rc<RefCell<Vec<Value>>>),
    Dict(Rc<RefCell<Map>>),
    Instance(Rc<RefCell<KyroInstance>>),
    Class(Rc<KyroClass>),
    Callable(Rc<dyn KyroCallable>),
    Upvalue(UpvalueRef),
    Upvalues(Rc<[UpvalueRef]>),
    Defaults(Rc<[KyroFunction]>),
    Environment(EnvRef),
    Task(Rc<Task>),
}

enum Candidate {
    List(Weak<RefCell<Vec<Value>>>),
    Dict(Weak<RefCell<Map>>),
    Instance(Weak<RefCell<KyroInstance>>),
    Upvalue(Weak<RefCell<Upvalue>>),
}

pub type Visit<'a> = dyn FnMut(Node) + 'a;

impl Value {
    pub fn list(elements: Vec<Value>) -> Self {
        let list = Rc::new(RefCell::new(elements));
        track(Candidate::List(Rc::downgrade(&list)));
        Self::List(list)
    }

    pub fn dict(entries: Map) -> Self {
        let dict = Rc::new(RefCell::new(entries));
        track(Candidate::Dict(Rc::downgrade(&dict)));
        Self::Dict(dict)
    }

    pub fn trace(&self, visit: &mut Visit) {
        match self {
            Self::List(list) => visit(Node::List(list.clone())),
            Self::Dict(dict) => visit(Node::Dict(dict.clone())),
            Self::Instance(instance) => visit(Node::Instance(instance.clone())),
            Self::Class(class) => visit(Node::Class(class.clone())),
            Self::Callable(callable) => visit(Node::Callable(callable.clone())),
            Self::Task(task) => visit(Node::Task(task.clone())),
            Self::Number(_)
            | Self::String(_)
            | Self::Bool(_)
            | Self::Nil
            | Self::Slice(_)
            | Self::Undefined => {}
        }
    }
}

impl KyroInstance {
    pub fn create(class: Rc<KyroClass>, fields: Map) -> Rc<RefCell<Self>> {
        let instance = Rc::new(RefCell::new(Self { class, fields }));
        track(Candidate::Instance(Rc::downgrade(&instance)));
        instance
    }
}

impl Upvalue {
    pub fn create(index: usize) -> UpvalueRef {
        let upvalue = Rc::new(RefCell::new(Self::Open(index)));
        track(Candidate::Upvalue(Rc::downgrade(&upvalue)));
        upvalue
    }
}

impl Node {
    fn address(&self) -> usize {
        match self {
            Self::List(rc) => Rc::as_ptr(rc).addr(),
            Self::Dict(rc) => Rc::as_ptr(rc).addr(),
            Self::Instance(rc) => Rc::as_ptr(rc).addr(),
            Self::Class(rc) => Rc::as_ptr(rc).addr(),
            Self::Callable(rc) => Rc::as_ptr(rc).addr(),
            Self::Upvalue(rc) => Rc::as_ptr(rc).addr(),
            Self::Upvalues(rc) => Rc::as_ptr(rc).addr(),
            Self::Defaults(rc) => Rc::as_ptr(rc).addr(),
            Self::Environment(rc) => Rc::as_ptr(rc).addr(),
            Self::Task(rc) => Rc::as_ptr(rc).addr(),
        }
    }

    fn references(&self) -> usize {
        let count = match self {
            Self::List(rc) => Rc::strong_count(rc),
            Self::Dict(rc) => Rc::strong_count(rc),
            Self::Instance(rc) => Rc::strong_count(rc),
            Self::Class(rc) => Rc::strong_count(rc),
            Self::Callable(rc) => Rc::strong_count(rc),
            Self::Upvalue(rc) => Rc::strong_count(rc),
            Self::Upvalues(rc) => Rc::strong_count(rc),
            Self::Defaults(rc) => Rc::strong_count(rc),
            Self::Environment(rc) => Rc::strong_count(rc),
            Self::Task(rc) => Rc::strong_count(rc),
        };
        count - 1
    }

    fn trace(&self, visit: &mut Visit) {
        match self {
            Self::List(list) => {
                if let Ok(list) = list.try_borrow() {
                    list.iter().for_each(|value| value.trace(visit));
                }
            }
            Self::Dict(dict) => {
                if let Ok(dict) = dict.try_borrow() {
                    dict.values().for_each(|value| value.trace(visit));
                }
            }
            Self::Instance(instance) => {
                if let Ok(instance) = instance.try_borrow() {
                    visit(Node::Class(instance.class.clone()));
                    instance.fields.values().for_each(|v| v.trace(visit));
                }
            }
            Self::Class(class) => {
                for superclass in &class.superclasses {
                    visit(Node::Class(superclass.clone()));
                }
                class.methods.values().for_each(|m| m.trace(visit));
                if let Ok(variables) = class.class_variables.try_borrow() {
                    variables.values().for_each(|value| value.trace(visit));
                }
            }
            Self::Callable(callable) => callable.trace(visit),
            Self::Upvalue(upvalue) => {
                if let Ok(Upvalue::Closed(value)) = upvalue.try_borrow().as_deref() {
                    value.trace(visit);
                }
            }
            Self::Upvalues(upvalues) => {
                for upvalue in upvalues.iter() {
                    visit(Node::Upvalue(upvalue.clone()));
                }
            }
            Self::Defaults(defaults) => defaults.iter().for_each(|f| f.trace(visit)),
            Self::Environment(environment) => {
                if let Ok(environment) = environment.try_borrow() {
                    environment.trace(visit);
                }
            }
            Self::Task(task) => task.trace(visit),
        }
    }

    fn empty(&self, trash: &mut Vec<Value>) {
        match self {
            Self::List(list) => {
                if let Ok(mut list) = list.try_borrow_mut() {
                    trash.append(&mut list);
                }
            }
            Self::Dict(dict) => {
                if let Ok(mut dict) = dict.try_borrow_mut() {
                    trash.extend(dict.drain(..).map(|(_, value)| value));
                }
            }
            Self::Instance(instance) => {
                if let Ok(mut instance) = instance.try_borrow_mut() {
                    trash.extend(instance.fields.drain(..).map(|(_, value)| value));
                }
            }
            Self::Class(class) => {
                if let Ok(mut variables) = class.class_variables.try_borrow_mut() {
                    trash.extend(variables.drain(..).map(|(_, value)| value));
                }
            }
            Self::Upvalue(upvalue) => {
                if let Ok(mut upvalue) = upvalue.try_borrow_mut()
                    && let Upvalue::Closed(value) = &mut *upvalue
                {
                    trash.push(std::mem::replace(value, Value::Nil));
                }
            }
            Self::Callable(_) | Self::Upvalues(_) | Self::Defaults(_) => {}
            Self::Environment(_) | Self::Task(_) => {}
        }
    }
}

impl Candidate {
    fn upgrade(&self) -> Option<Node> {
        match self {
            Self::List(weak) => weak.upgrade().map(Node::List),
            Self::Dict(weak) => weak.upgrade().map(Node::Dict),
            Self::Instance(weak) => weak.upgrade().map(Node::Instance),
            Self::Upvalue(weak) => weak.upgrade().map(Node::Upvalue),
        }
    }

    fn is_alive(&self) -> bool {
        let count = match self {
            Self::List(weak) => weak.strong_count(),
            Self::Dict(weak) => weak.strong_count(),
            Self::Instance(weak) => weak.strong_count(),
            Self::Upvalue(weak) => weak.strong_count(),
        };
        count > 0
    }
}

struct Collector {
    candidates: Vec<Candidate>,
    checked: usize,
    limit: usize,
}

thread_local! {
    static COLLECTOR: RefCell<Collector> = const {
        RefCell::new(Collector {
            candidates: Vec::new(),
            checked: 0,
            limit: YOUNG_LIMIT,
        })
    };
}

fn track(candidate: Candidate) {
    let is_full = COLLECTOR.with_borrow_mut(|collector| {
        collector.candidates.push(candidate);
        if collector.candidates.len() - collector.checked < YOUNG_LIMIT {
            return false;
        }
        let young = collector.candidates.split_off(collector.checked);
        let alive = young.into_iter().filter(Candidate::is_alive);
        collector.candidates.extend(alive);
        collector.checked = collector.candidates.len();
        collector.checked >= collector.limit
    });
    if is_full {
        collect();
    }
}

pub fn collect() -> usize {
    let mut graph = Graph::default();
    COLLECTOR.with_borrow_mut(|collector| {
        collector.candidates.retain(Candidate::is_alive);
        for candidate in &collector.candidates {
            if let Some(node) = candidate.upgrade() {
                graph.add(node);
            }
        }
    });

    let garbage = graph.into_garbage();
    let count = garbage.len();
    let mut trash = Vec::new();
    for node in &garbage {
        node.empty(&mut trash);
    }
    drop(garbage);
    drop(trash);

    COLLECTOR.with_borrow_mut(|collector| {
        collector.candidates.retain(Candidate::is_alive);
        collector.checked = collector.candidates.len();
        collector.limit = (collector.checked * 2).max(YOUNG_LIMIT);
    });
    count
}

#[derive(Default)]
struct Graph {
    nodes: Vec<Node>,
    internal: Vec<usize>,
    indexes: HashMap<usize, usize, BuildHasherDefault<AddressHasher>>,
}

impl Graph {
    fn add(&mut self, node: Node) -> usize {
        let next = self.nodes.len();
        let index = *self.indexes.entry(node.address()).or_insert(next);
        if index == next {
            self.internal.push(0);
            self.nodes.push(node);
        }
        index
    }

    fn into_garbage(mut self) -> Vec<Node> {
        let mut found = Vec::new();
        let mut index = 0;
        while index < self.nodes.len() {
            self.nodes[index].trace(&mut |node| found.push(node));
            for node in found.drain(..) {
                let target = self.add(node);
                self.internal[target] += 1;
            }
            index += 1;
        }

        let counts = self.nodes.iter().zip(&self.internal);
        let mut is_used: Vec<bool> = counts
            .map(|(node, &internal)| {
                debug_assert!(node.references() >= internal, "a trace visits too much");
                node.references() != internal
            })
            .collect();
        let mut queue: Vec<usize> = (0..self.nodes.len()).filter(|&i| is_used[i]).collect();
        while let Some(index) = queue.pop() {
            let indexes = &self.indexes;
            self.nodes[index].trace(&mut |node| {
                if let Some(&target) = indexes.get(&node.address())
                    && !std::mem::replace(&mut is_used[target], true)
                {
                    queue.push(target);
                }
            });
        }

        let mut is_used = is_used.into_iter();
        self.nodes.retain(|_| is_used.next() == Some(false));
        self.nodes
    }
}

#[derive(Default)]
struct AddressHasher(u64);

impl Hasher for AddressHasher {
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_usize(byte.into());
        }
    }

    fn write_usize(&mut self, value: usize) {
        let mixed = (self.0 ^ value as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.0 = mixed ^ (mixed >> 32);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}
