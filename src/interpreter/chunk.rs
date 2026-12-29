use crate::{interpreter::value::Value, parser::tokens::Token};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    Greater,
    GreaterEqual,
    Less,
    LessEqual,
    Equal,
    NotEqual,
}

#[derive(Debug, Clone, Copy)]
pub enum Op {
    Const(u32),
    Nil,
    True,
    False,
    Pop,
    Dup,

    GetLocal(u32),
    SetLocal(u32),
    SetImplicit(u32),
    DefineLocal(u32),
    Undefine(u32),
    GetUpvalue(u32),
    SetUpvalue(u32),
    CloseUpvalues(u32),
    ClearLocals { from: u32, to: u32 },
    GetGlobal { token: u32 },
    SetGlobal { token: u32 },
    DefineGlobal { token: u32 },
    AssignGlobal { token: u32 },
    AssignImplicit(u32),

    Binary(BinaryOp),
    Negate,
    Not,
    Invert,

    Jump(u32),
    JumpIfFalse(u32),
    JumpIfFalsePeek(u32),
    JumpIfTruePeek(u32),

    Call(u32),
    CallKeyword(u32),
    CallMethod(u32),
    Return,
    Await,

    GetAttr { token: u32 },
    SetAttr { token: u32 },
    StoreAttr { token: u32 },
    GetSuper { token: u32 },
    GetIndex,
    SetIndex,
    StoreIndex,

    List(u32),
    Dict(u32),
    Slice { start: bool, end: bool, step: bool },
    Interpolate(u32),
    Echo,

    IterStart { slot: u32, comprehension: bool },
    IterNext { slot: u32, exit: u32 },
    Append(u32),

    DestructureList(u32),
    DestructureDict(u32),
    Unpack { values: u32, targets: u32 },
    UnpackItem(u32),

    Closure(u32),
    Decorate { method: bool },
    BindDecorated,
    Superclasses { class: u32, slot: u32 },
    Class(u32),

    PushHandler { target: u32, slot: u32 },
    PopHandler,
    Throw,
}

#[derive(Debug, Clone, Copy)]
pub struct UpvalueSource {
    pub is_local: bool,
    pub index: u32,
}

pub enum DefaultValue {
    Constant(Value),
    Computed(Rc<Proto>),
}

pub struct Param {
    pub name: String,
    pub default: Option<DefaultValue>,
}

pub struct MethodCall {
    pub args: u32,
    pub paren: Token,
    pub keywords: Option<Rc<[Option<Token>]>>,
}

pub struct ClassSpec {
    pub name: String,
    pub doc: Option<String>,
    pub superclasses: Vec<Token>,
    pub variables: Vec<String>,
    pub methods: Vec<String>,
}

#[derive(Default)]
pub struct Proto {
    pub name: String,
    pub doc: Option<String>,
    pub is_property: bool,
    pub is_async: bool,
    pub is_initializer: bool,
    pub params: Vec<Param>,
    pub self_slot: Option<u32>,
    pub slots: u32,

    pub code: Vec<Op>,
    pub positions: Vec<u32>,
    pub tokens: Vec<Token>,
    pub constants: Vec<Value>,
    pub protos: Vec<Rc<Proto>>,
    pub upvalues: Vec<UpvalueSource>,
    pub keyword_calls: Vec<Rc<[Option<Token>]>>,
    pub method_calls: Vec<MethodCall>,
    pub destructures: Vec<Vec<String>>,
    pub classes: Vec<ClassSpec>,
}
