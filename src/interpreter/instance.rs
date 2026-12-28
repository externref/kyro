use crate::interpreter::{class::KyroClass, value::Map};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

pub struct KyroInstance {
    pub class: Rc<KyroClass>,
    pub fields: Map,
}

const MAX_DROP_DEPTH: usize = 100;

thread_local! {
    static DROP_DEPTH: Cell<usize> = const { Cell::new(0) };
    static POSTPONED: RefCell<Vec<Map>> = const { RefCell::new(Vec::new()) };
}

impl Drop for KyroInstance {
    fn drop(&mut self) {
        if self.fields.is_empty() {
            return;
        }
        let fields = std::mem::take(&mut self.fields);
        let depth = DROP_DEPTH.get();
        if depth >= MAX_DROP_DEPTH {
            let _ = POSTPONED.try_with(|postponed| postponed.borrow_mut().push(fields));
            return;
        }

        DROP_DEPTH.set(depth + 1);
        drop(fields);
        if depth == 0 {
            while let Ok(Some(fields)) = POSTPONED.try_with(|all| all.borrow_mut().pop()) {
                drop(fields);
            }
        }
        DROP_DEPTH.set(depth);
    }
}
