use crate::parser::tokens::{Literal, Position, Source, Token, TokenType};
use std::rc::Rc;

pub struct Scanner {
    source: Rc<Source>,
    chars: Vec<char>,
    positions: Vec<Position>,
    tokens: Vec<Token>,
    start: usize,
    current: usize,
    errors: Vec<(Token, String)>,
}

impl Scanner {
    pub fn new(name: &str, text: &str) -> Self {
        let mut position = Position { line: 1, column: 0 };
        let mut positions = Vec::new();
        for c in text.chars() {
            positions.push(position);
            if c == '\n' {
                position.line += 1;
                position.column = 0;
            } else {
                position.column += 1;
            }
        }
        let source = Rc::new(Source {
            name: name.to_string(),
            text: text.to_string(),
        });
        Self::for_part(source, text.chars().collect(), positions)
    }

    pub fn for_part(source: Rc<Source>, chars: Vec<char>, positions: Vec<Position>) -> Self {
        Self {
            source,
            chars,
            positions,
            tokens: Vec::new(),
            start: 0,
            current: 0,
            errors: Vec::new(),
        }
    }

    pub fn scan_tokens(mut self) -> (Vec<Token>, Vec<(Token, String)>) {
        let mut end = 0;
        while !self.is_at_end() {
            self.start = self.current;
            let count = self.tokens.len();
            self.scan_token();
            if self.tokens.len() > count {
                end = self.current;
            }
        }

        let mut position = Position { line: 1, column: 0 };
        if let Some(last) = self.positions.get(end.saturating_sub(1)) {
            position = *last;
            position.column += u32::from(end > 0);
        }
        let mut eof = self.token(TokenType::Eof, "", None);
        eof.position = position;
        self.tokens.push(eof);
        (self.tokens, self.errors)
    }

    fn token(&self, r#type: TokenType, lexeme: &str, literal: Option<Literal>) -> Token {
        Token {
            r#type,
            lexeme: lexeme.to_string(),
            literal,
            position: self.positions.get(self.start).copied().unwrap_or_default(),
            source: self.source.clone(),
            value_positions: None,
        }
    }

    fn add_string(&mut self, value: String, indexes: Vec<usize>) {
        let positions = value.contains("${").then(|| {
            let positions = indexes.iter().map(|&index| self.positions[index]);
            Rc::new(positions.collect())
        });
        let text = self.text();
        self.add_token_with_text(TokenType::String, text, Some(Literal::String(value)));
        if let Some(token) = self.tokens.last_mut() {
            token.value_positions = positions;
        }
    }

    fn text(&self) -> String {
        self.chars[self.start..self.current].iter().collect()
    }

    fn scan_token(&mut self) {
        let c = self.advance();
        match c {
            '(' => self.add_token(TokenType::LeftParen),
            ')' => self.add_token(TokenType::RightParen),
            '{' => self.add_token(TokenType::LeftBrace),
            '}' => self.add_token(TokenType::RightBrace),
            '[' => self.add_token(TokenType::LeftBracket),
            ']' => self.add_token(TokenType::RightBracket),
            ':' => self.add_token(TokenType::Colon),
            '?' => self.add_token(TokenType::Question),
            ',' => self.add_token(TokenType::Comma),
            '.' => self.add_token(TokenType::Dot),
            '-' => {
                let t = if self.matches('>') {
                    TokenType::Arrow
                } else if self.matches('=') {
                    TokenType::MinusEqual
                } else {
                    TokenType::Minus
                };
                self.add_token(t);
            }
            '+' => {
                let t = if self.matches('=') {
                    TokenType::PlusEqual
                } else {
                    TokenType::Plus
                };
                self.add_token(t);
            }
            ';' => self.add_token(TokenType::Semicolon),
            '*' => {
                let t = if self.matches('=') {
                    TokenType::StarEqual
                } else {
                    TokenType::Star
                };
                self.add_token(t);
            }
            '%' => {
                let t = if self.matches('=') {
                    TokenType::PercentEqual
                } else {
                    TokenType::Percent
                };
                self.add_token(t);
            }
            '&' => self.add_token(TokenType::Ampersand),
            '|' => {
                let t = if self.matches('>') {
                    TokenType::PipeGreater
                } else {
                    TokenType::Pipe
                };
                self.add_token(t);
            }
            '^' => self.add_token(TokenType::Caret),
            '~' => self.add_token(TokenType::Tilde),

            '!' => {
                let t = if self.matches('=') {
                    TokenType::BangEqual
                } else {
                    TokenType::Bang
                };
                self.add_token(t);
            }

            '=' => {
                let t = if self.matches('=') {
                    TokenType::EqualEqual
                } else {
                    TokenType::Equal
                };
                self.add_token(t);
            }

            '<' => {
                let t = if self.matches('=') {
                    TokenType::LessEqual
                } else if self.matches('<') {
                    TokenType::LessLess
                } else {
                    TokenType::Less
                };
                self.add_token(t);
            }

            '>' => {
                let t = if self.matches('=') {
                    TokenType::GreaterEqual
                } else if self.matches('>') {
                    TokenType::GreaterGreater
                } else {
                    TokenType::Greater
                };
                self.add_token(t);
            }

            '/' => {
                if self.matches('/') {
                    while self.peek() != '\n' && !self.is_at_end() {
                        self.advance();
                    }
                } else if self.matches('=') {
                    self.add_token(TokenType::SlashEqual);
                } else {
                    self.add_token(TokenType::Slash);
                }
            }

            ' ' | '\r' | '\t' | '\n' => {}

            '"' => {
                if self.peek() == '"' && self.peek_next() == '"' {
                    self.advance();
                    self.advance();
                    self.raw_string();
                } else {
                    self.string();
                }
            }

            _ => {
                if Self::is_digit(c) {
                    self.number();
                } else if Self::is_alpha(c) {
                    self.identifier();
                } else {
                    let err_char = c.to_string();
                    self.error("Unexpected character.", &err_char);
                }
            }
        }
    }

    fn peek_third(&self) -> char {
        if self.current + 2 >= self.chars.len() {
            '\0'
        } else {
            self.chars[self.current + 2]
        }
    }

    fn raw_string(&mut self) {
        let mut value = String::new();
        let mut indexes = Vec::new();

        while !(self.peek() == '"' && self.peek_next() == '"' && self.peek_third() == '"')
            && !self.is_at_end()
        {
            indexes.push(self.current);
            value.push(self.advance());
        }

        if self.is_at_end() {
            self.error("Unterminated multi-line raw string.", "\"\"\"");
            return;
        }

        self.advance();
        self.advance();
        self.advance();
        self.add_string(value, indexes);
    }

    fn identifier(&mut self) {
        while Self::is_alpha_numeric(self.peek()) {
            self.advance();
        }
        let text: String = self.text();
        let token_type = Self::keyword(&text).unwrap_or(TokenType::Identifier);
        self.add_token_with_text(token_type, text, None);
    }

    fn number(&mut self) {
        if self.chars[self.start] == '0' && (self.peek() == 'x' || self.peek() == 'X') {
            self.advance(); // Consume 'x' or 'X'
            while self.peek().is_ascii_hexdigit() {
                self.advance();
            }
            let text: String = self.text();
            let value = u32::from_str_radix(&text[2..], 16).unwrap_or(0) as f64;
            self.add_token_with_text(TokenType::Number, text, Some(Literal::Number(value)));
            return;
        }

        while Self::is_digit(self.peek()) {
            self.advance();
        }
        if self.peek() == '.' && Self::is_digit(self.peek_next()) {
            self.advance();
            while Self::is_digit(self.peek()) {
                self.advance();
            }
        }
        let text: String = self.text();
        let value: f64 = text.parse().unwrap();
        self.add_token_with_text(TokenType::Number, text, Some(Literal::Number(value)));
    }

    fn string(&mut self) {
        let mut value = String::new();
        let mut indexes = Vec::new();

        while self.peek() != '"' && !self.is_at_end() {
            indexes.push(self.current);
            let c = self.advance();
            if c != '\\' || self.is_at_end() {
                value.push(c);
                continue;
            }
            match self.advance() {
                'n' => value.push('\n'),
                't' => value.push('\t'),
                'r' => value.push('\r'),
                '\\' => value.push('\\'),
                '"' => value.push('"'),
                other => {
                    indexes.push(self.current - 1);
                    value.push('\\');
                    value.push(other);
                }
            }
        }

        if self.is_at_end() {
            self.error("Unterminated string.", "\"");
            return;
        }

        self.advance();
        self.add_string(value, indexes);
    }

    fn matches(&mut self, expected: char) -> bool {
        if self.is_at_end() {
            return false;
        }
        if self.chars[self.current] != expected {
            return false;
        }
        self.current += 1;
        true
    }

    fn peek(&self) -> char {
        if self.is_at_end() {
            '\0'
        } else {
            self.chars[self.current]
        }
    }

    fn peek_next(&self) -> char {
        if self.current + 1 >= self.chars.len() {
            '\0'
        } else {
            self.chars[self.current + 1]
        }
    }

    fn is_at_end(&self) -> bool {
        self.current >= self.chars.len()
    }

    fn advance(&mut self) -> char {
        let c = self.chars[self.current];
        self.current += 1;
        c
    }

    fn add_token(&mut self, token_type: TokenType) {
        let text: String = self.text();
        self.add_token_with_text(token_type, text, None);
    }

    fn add_token_with_text(
        &mut self,
        token_type: TokenType,
        text: String,
        literal: Option<Literal>,
    ) {
        let token = self.token(token_type, &text, literal);
        self.tokens.push(token);
    }

    pub fn keyword(text: &str) -> Option<TokenType> {
        match text {
            "and" => Some(TokenType::And),
            "class" => Some(TokenType::Class),
            "else" => Some(TokenType::Else),
            "false" => Some(TokenType::False),
            "for" => Some(TokenType::For),
            "fn" => Some(TokenType::Fn),
            "property" => Some(TokenType::Property),
            "if" => Some(TokenType::If),
            "in" => Some(TokenType::In),
            "nil" => Some(TokenType::Nil),
            "or" => Some(TokenType::Or),
            "echo" => Some(TokenType::Echo),
            "return" => Some(TokenType::Return),
            "super" => Some(TokenType::Super),
            "self" => Some(TokenType::This),
            "true" => Some(TokenType::True),
            "var" => Some(TokenType::Var),
            "while" => Some(TokenType::While),
            "try" => Some(TokenType::Try),
            "catch" => Some(TokenType::Catch),
            "throw" => Some(TokenType::Throw),
            "break" => Some(TokenType::Break),
            "continue" => Some(TokenType::Continue),
            "async" => Some(TokenType::Async),
            "await" => Some(TokenType::Await),
            _ => None,
        }
    }

    fn is_digit(c: char) -> bool {
        c.is_ascii_digit()
    }

    fn is_alpha(c: char) -> bool {
        c.is_ascii_alphabetic() || c == '_'
    }

    fn is_alpha_numeric(c: char) -> bool {
        Self::is_alpha(c) || Self::is_digit(c)
    }

    fn error(&mut self, message: &str, lexeme: &str) {
        let token = self.token(TokenType::Eof, lexeme, None);
        self.errors.push((token, message.to_string()));
    }
}
