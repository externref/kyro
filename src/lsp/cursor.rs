use super::analysis::{Analysis, end_of};
use crate::parser::{
    expr::Expr,
    parser::Parser,
    scanner::Scanner,
    tokens::{Position, Token, TokenType},
};

pub enum Place {
    Code(usize),
    Text(usize),
    Comment,
}

pub struct Call {
    pub callee: Vec<Token>,
    pub argument: usize,
    pub keyword: Option<String>,
    pub is_declaration: bool,
}

pub fn place(chars: &[char], offset: usize) -> Place {
    let mut index = 0;
    while index < offset {
        let rest = &chars[index..];
        if rest.starts_with(&['/', '/']) {
            let Some(length) = rest.iter().position(|&c| c == '\n') else {
                return Place::Comment;
            };
            if index + length >= offset {
                return Place::Comment;
            }
            index += length;
        } else if rest[0] == '"' {
            let is_raw = rest.starts_with(&['"', '"', '"']);
            let start = index + if is_raw { 3 } else { 1 };
            let end = string_end(chars, start, is_raw);
            if offset < start {
                return Place::Text(start);
            }
            if offset <= end {
                return inside_string(chars, start, offset);
            }
            index = end + if is_raw { 3 } else { 1 };
        } else {
            index += 1;
        }
    }
    Place::Code(0)
}

fn string_end(chars: &[char], start: usize, is_raw: bool) -> usize {
    let mut end = start;
    while end < chars.len() {
        if is_raw && chars[end..].starts_with(&['"', '"', '"']) || !is_raw && chars[end] == '"' {
            break;
        }
        end += if chars[end] == '\\' && !is_raw { 2 } else { 1 };
    }
    end.min(chars.len())
}

fn inside_string(chars: &[char], start: usize, offset: usize) -> Place {
    let text = &chars[start..offset];
    let open = text.windows(2).rposition(|pair| pair == ['$', '{']);
    match open {
        Some(open) if !text[open..].contains(&'}') => Place::Code(start + open + 2),
        _ => Place::Text(start),
    }
}

pub fn tokens_before(analysis: &Analysis, start: usize, offset: usize) -> Vec<Token> {
    let mut position = analysis.position(start);
    let chars = analysis.chars[start..offset].to_vec();
    let mut positions = Vec::with_capacity(chars.len());
    for &c in &chars {
        positions.push(position);
        if c == '\n' {
            position = Position {
                line: position.line + 1,
                column: 0,
            };
        } else {
            position.column += 1;
        }
    }
    let source = analysis.tokens[0].source.clone();
    let (mut tokens, _) = Scanner::for_part(source, chars, positions).scan_tokens();
    tokens.pop();
    tokens
}

pub fn pop_partial_word(tokens: &mut Vec<Token>, position: Position) -> String {
    let is_word = tokens.last().is_some_and(|token| {
        let is_name = token
            .lexeme
            .starts_with(|c: char| c.is_alphabetic() || c == '_');
        is_name && end_of(token) == position
    });
    let word = if is_word { tokens.pop() } else { None };
    word.map_or(String::new(), |token| token.lexeme)
}

fn opening(tokens: &[Token], close: usize) -> Option<usize> {
    let mut depth = 0;
    for index in (0..=close).rev() {
        match tokens[index].r#type {
            TokenType::RightParen | TokenType::RightBracket | TokenType::RightBrace => depth += 1,
            TokenType::LeftParen | TokenType::LeftBracket | TokenType::LeftBrace => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

// the tokens of an expression such as `a.b(c)[d]` at the end
pub fn trailing_expression(tokens: &[Token]) -> &[Token] {
    let nothing = &tokens[tokens.len()..];
    let mut start = tokens.len();
    loop {
        let Some(index) = start.checked_sub(1) else {
            return nothing;
        };
        match tokens[index].r#type {
            TokenType::RightParen | TokenType::RightBracket => {
                let Some(open) = opening(tokens, index) else {
                    return nothing;
                };
                start = open;
                let is_called = open > 0
                    && matches!(
                        tokens[open - 1].r#type,
                        TokenType::Identifier
                            | TokenType::This
                            | TokenType::String
                            | TokenType::RightParen
                            | TokenType::RightBracket
                    );
                if is_called {
                    continue;
                }
            }
            TokenType::RightBrace => {
                let Some(open) = opening(tokens, index) else {
                    return nothing;
                };
                start = open;
            }
            TokenType::Identifier
            | TokenType::This
            | TokenType::Super
            | TokenType::String
            | TokenType::Number => start = index,
            _ => return nothing,
        }
        if start > 0 && tokens[start - 1].r#type == TokenType::Dot {
            start -= 1;
            continue;
        }
        return &tokens[start..];
    }
}

pub fn parse(tokens: &[Token]) -> Option<Expr> {
    let mut tokens = tokens.to_vec();
    let end = tokens.last()?.replaced(TokenType::Eof, "");
    tokens.push(end);
    Parser::new(tokens).expression().ok()
}

pub fn enclosing_call(tokens: &[Token]) -> Option<Call> {
    let mut argument = 0;
    let mut argument_start = tokens.len();
    let mut index = tokens.len();
    while index > 0 {
        index -= 1;
        match tokens[index].r#type {
            TokenType::RightParen | TokenType::RightBracket | TokenType::RightBrace => {
                index = opening(tokens, index)?;
            }
            TokenType::Comma => {
                if argument == 0 {
                    argument_start = index + 1;
                }
                argument += 1;
            }
            TokenType::LeftBracket => argument = 0,
            TokenType::LeftBrace => {
                if index > 0 && tokens[index - 1].r#type == TokenType::RightParen {
                    return None;
                }
                argument = 0;
            }
            TokenType::Semicolon => return None,
            TokenType::LeftParen => {
                if argument == 0 {
                    argument_start = index + 1;
                }
                let before = &tokens[..index];
                let callee = trailing_expression(before).to_vec();
                let declares = |at: Option<usize>| {
                    at.is_some_and(|at| {
                        let r#type = &before[at].r#type;
                        matches!(r#type, TokenType::Fn | TokenType::Property)
                    })
                };
                let is_declaration = declares(before.len().checked_sub(1))
                    || declares(before.len().checked_sub(callee.len() + 1));
                if callee.is_empty() && !is_declaration {
                    return None;
                }
                let keyword = match &tokens[argument_start.min(tokens.len())..] {
                    [name, equal, ..] if equal.r#type == TokenType::Equal => {
                        Some(name.lexeme.clone())
                    }
                    _ => None,
                };
                return Some(Call {
                    callee,
                    argument,
                    keyword,
                    is_declaration,
                });
            }
            _ => {}
        }
    }
    None
}
