use std::rc::Rc;

#[rustfmt::skip]
#[derive(Debug, Clone, PartialEq)]
pub enum TokenType {
    LeftParen, RightParen, LeftBrace, RightBrace,
    LeftBracket, RightBracket, Colon, Question,
    Comma, Dot, Minus, Plus, Semicolon, Slash, Star, Percent,
    Bang, BangEqual, Equal, EqualEqual,
    PlusEqual, MinusEqual, StarEqual, SlashEqual, PercentEqual,
    Greater, GreaterEqual, Less, LessEqual,
    Identifier, String, Number,
    And, Class, Else, False, Fn, Property, For, If, Nil, Or,
    Echo, Return, Super, This, True, Var, While,
    Try, Catch, Throw,
    Break, Continue, Async, Await,
    In, Ampersand, Pipe, PipeGreater, Caret, Tilde,
    LessLess, GreaterGreater,
    Arrow,
    Eof,
}

#[derive(Debug, Clone)]
pub enum Literal {
    Number(f64),
    String(String),
    Bool(bool),
    Nil,
}

#[derive(Debug, Default)]
pub struct Source {
    pub name: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    pub line: u32,
    pub column: u32,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub r#type: TokenType,
    pub lexeme: String,
    pub literal: Option<Literal>,
    pub position: Position,
    pub source: Rc<Source>,
    pub value_positions: Option<Rc<Vec<Position>>>,
}

impl Token {
    pub fn unknown() -> Self {
        Self {
            r#type: TokenType::Eof,
            lexeme: String::new(),
            literal: None,
            position: Position::default(),
            source: Rc::default(),
            value_positions: None,
        }
    }

    pub fn replaced(&self, r#type: TokenType, lexeme: &str) -> Self {
        Self {
            r#type,
            lexeme: lexeme.to_string(),
            literal: None,
            position: self.position,
            source: self.source.clone(),
            value_positions: None,
        }
    }

    pub fn location(&self) -> String {
        let Position { line, column } = self.position;
        format!("{}:{line}:{}", self.source.name, column + 1)
    }
}

impl std::fmt::Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} {} {:?}", self.r#type, self.lexeme, self.literal)
    }
}
