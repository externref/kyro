use crate::parser::{
    expr::{Argument, Expr},
    scanner::Scanner,
    stmt::{Parameter, Stmt},
    tokens::{Literal, Token, TokenType},
};

#[derive(Debug)]
pub struct ParseError;

pub struct Parser {
    tokens: Vec<Token>,
    current: usize,
    next_id: usize,
    pub errors: Vec<(Token, String)>,
    pub module_doc: Option<String>,
}

fn is_assignable(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::Variable { .. } | Expr::Get { .. } | Expr::Subscript { .. }
    )
}

impl Parser {
    pub fn new(tokens: Vec<Token>, start_id: usize) -> Self {
        Self {
            tokens,
            current: 0,
            next_id: start_id,
            errors: Vec::new(),
            module_doc: None,
        }
    }

    pub fn get_next_id_counter(&self) -> usize {
        self.next_id
    }

    fn get_next_id(&mut self) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn parse(&mut self) -> Vec<Stmt> {
        let mut statements = Vec::new();

        while !self.is_at_end() {
            if let Some(stmt) = self.declaration() {
                statements.push(stmt);
            }
        }

        if let Some(Stmt::Expression(Expr::Literal(Literal::String(s)))) = statements.first() {
            self.module_doc = Some(s.clone());
            statements.remove(0);
        }

        statements
    }

    fn declaration(&mut self) -> Option<Stmt> {
        let result = match self.peek().r#type {
            TokenType::Fn => {
                self.advance();
                self.function("function", false)
            }
            TokenType::Property => {
                self.advance();
                self.function("property", true)
            }
            TokenType::Var => {
                self.advance();
                self.var_declaration()
            }
            TokenType::Class => {
                self.advance();
                self.class_declaration()
            }
            _ => self.statement(),
        };

        match result {
            Ok(stmt) => Some(stmt),
            Err(_) => {
                self.synchronize();
                None
            }
        }
    }

    fn class_declaration(&mut self) -> Result<Stmt, ParseError> {
        let name = self.consume(TokenType::Identifier, "Expect class name.")?;

        let mut super_classes = Vec::new();
        if self.match_token(&[TokenType::Less]) {
            loop {
                self.consume(TokenType::Identifier, "Expect superclass name.")?;
                let id = self.get_next_id();
                super_classes.push(Expr::Variable {
                    name: self.previous().clone(),
                    id,
                });
                if !self.match_token(&[TokenType::Comma]) {
                    break;
                }
            }
        }

        self.consume(TokenType::LeftBrace, "Expect '{' before class body.")?;
        let mut doc = None;
        if self.check(&TokenType::String) {
            let token = self.advance().clone();
            if let Some(Literal::String(s)) = &token.literal {
                doc = Some(s.clone());
                self.consume(TokenType::Semicolon, "Expect ';' after class docstring.")?;
            }
        }

        let mut methods = Vec::new();
        let mut class_variables = Vec::new();

        while !self.check(&TokenType::RightBrace) && !self.is_at_end() {
            if self.match_token(&[TokenType::Var]) {
                let var_stmt = self.var_declaration()?;
                class_variables.push(var_stmt);
            } else if self.match_token(&[TokenType::Property]) {
                methods.push(self.function("property", true)?);
            } else {
                self.consume(
                    TokenType::Fn,
                    "Expect 'fn' or 'property' before method declaration.",
                )?;
                methods.push(self.function("method", false)?);
            }
        }
        self.consume(TokenType::RightBrace, "Expect '}' after class body.")?;

        Ok(Stmt::Class {
            name,
            super_classes,
            methods,
            class_variables,
            doc,
        })
    }

    fn function(&mut self, kind: &str, is_property: bool) -> Result<Stmt, ParseError> {
        let name = self.consume(TokenType::Identifier, &format!("Expect {} name.", kind))?;

        self.consume(
            TokenType::LeftParen,
            &format!("Expect '(' after {} name.", kind),
        )?;

        let mut params = Vec::new();

        if !self.check(&TokenType::RightParen) {
            loop {
                let param_name =
                    if self.check(&TokenType::Identifier) || self.check(&TokenType::This) {
                        self.advance().clone()
                    } else {
                        return Err(self.error(&self.peek().clone(), "Expect parameter name."));
                    };

                let mut default_value = None;
                if self.match_token(&[TokenType::Equal]) {
                    default_value = Some(self.expression()?);
                }

                params.push(Parameter {
                    name: param_name,
                    default_value,
                });

                if !self.match_token(&[TokenType::Comma]) {
                    break;
                }
            }
        }

        self.consume(TokenType::RightParen, "Expect ')' after parameters.")?;

        self.consume(
            TokenType::LeftBrace,
            &format!("Expect '{{' before {} body.", kind),
        )?;
        let mut body = self.block()?;
        let mut doc = None;
        if let Some(Stmt::Expression(Expr::Literal(Literal::String(s)))) = body.first() {
            doc = Some(s.clone());
            body.remove(0);
        }

        let mut decorators = Vec::new();
        if self.check(&TokenType::PipeGreater) {
            while self.match_token(&[TokenType::PipeGreater]) {
                decorators.push(self.or()?);
            }
            self.match_token(&[TokenType::Semicolon]);
        }

        Ok(Stmt::Function {
            name,
            params,
            body,
            doc,
            is_property,
            decorators,
        })
    }
    fn var_declaration(&mut self) -> Result<Stmt, ParseError> {
        if self.match_token(&[TokenType::LeftBracket]) {
            let names = self.destructure_names()?;
            self.consume(
                TokenType::RightBracket,
                "Expect ']' after destructuring variables.",
            )?;
            self.consume(TokenType::Equal, "Expect '=' in destructuring assignment.")?;
            let initializer = self.expression()?;
            self.consume(
                TokenType::Semicolon,
                "Expect ';' after destructuring declaration.",
            )?;
            return Ok(Stmt::VarDestructure {
                names,
                is_dict: false,
                initializer,
            });
        }

        if self.match_token(&[TokenType::LeftBrace]) {
            let names = self.destructure_names()?;
            self.consume(
                TokenType::RightBrace,
                "Expect '}' after destructuring variables.",
            )?;
            self.consume(TokenType::Equal, "Expect '=' in destructuring assignment.")?;
            let initializer = self.expression()?;
            self.consume(
                TokenType::Semicolon,
                "Expect ';' after destructuring declaration.",
            )?;
            return Ok(Stmt::VarDestructure {
                names,
                is_dict: true,
                initializer,
            });
        }

        let first_name = self.consume(TokenType::Identifier, "Expect variable name.")?;

        if self.check(&TokenType::Comma) {
            let mut names = vec![first_name];
            while self.match_token(&[TokenType::Comma]) {
                names.push(self.consume(TokenType::Identifier, "Expect variable name after ','.")?);
            }

            self.consume(TokenType::Equal, "Expect '=' in variable declaration.")?;

            let mut initializers = vec![self.ternary()?];
            while self.match_token(&[TokenType::Comma]) {
                initializers.push(self.ternary()?);
            }

            self.consume(
                TokenType::Semicolon,
                "Expect ';' after variable declaration.",
            )?;

            let id = self.get_next_id();
            let initializer_expr = if initializers.len() == 1 {
                initializers.remove(0)
            } else {
                Expr::List {
                    elements: initializers,
                    id,
                }
            };

            return Ok(Stmt::VarDestructure {
                names,
                is_dict: false,
                initializer: initializer_expr,
            });
        }

        let initializer = if self.match_token(&[TokenType::Equal]) {
            Some(self.expression()?)
        } else {
            None
        };

        self.consume(
            TokenType::Semicolon,
            "Expect ';' after variable declaration.",
        )?;

        Ok(Stmt::Var {
            name: first_name,
            initializer,
        })
    }

    fn destructure_names(&mut self) -> Result<Vec<Token>, ParseError> {
        let mut names = Vec::new();
        loop {
            names.push(self.consume(
                TokenType::Identifier,
                "Expect variable name in destructuring.",
            )?);
            if !self.match_token(&[TokenType::Comma]) {
                break;
            }
        }
        Ok(names)
    }

    fn statement(&mut self) -> Result<Stmt, ParseError> {
        match self.peek().r#type {
            TokenType::Echo => {
                self.advance();
                self.echo_statement()
            }
            TokenType::Break => {
                self.advance();
                self.break_statement()
            }
            TokenType::Continue => {
                self.advance();
                self.continue_statement()
            }
            TokenType::Try => {
                self.advance();
                self.try_statement()
            }
            TokenType::Throw => {
                self.advance();
                self.throw_statement()
            }
            TokenType::LeftBrace => {
                self.advance();
                Ok(Stmt::Block(self.block()?))
            }
            TokenType::If => {
                self.advance();
                self.if_statement()
            }
            TokenType::While => {
                self.advance();
                self.while_statement()
            }
            TokenType::For => {
                self.advance();
                self.for_statement()
            }
            TokenType::Return => {
                self.advance();
                self.return_statement()
            }
            _ => self.expression_statement(),
        }
    }

    fn try_statement(&mut self) -> Result<Stmt, ParseError> {
        self.consume(TokenType::LeftBrace, "Expect '{' before try block.")?;
        let try_branch = Box::new(Stmt::Block(self.block()?));

        self.consume(TokenType::Catch, "Expect 'catch' after try block.")?;
        self.consume(TokenType::LeftParen, "Expect '(' after 'catch'.")?;
        let exception_var =
            self.consume(TokenType::Identifier, "Expect exception variable name.")?;
        self.consume(
            TokenType::RightParen,
            "Expect ')' after exception variable.",
        )?;

        self.consume(TokenType::LeftBrace, "Expect '{' before catch block.")?;
        let catch_branch = Box::new(Stmt::Block(self.block()?));

        Ok(Stmt::TryCatch {
            try_branch,
            exception_var,
            catch_branch,
        })
    }

    fn throw_statement(&mut self) -> Result<Stmt, ParseError> {
        let keyword = self.previous().clone();
        let value = self.expression()?;
        self.consume(TokenType::Semicolon, "Expect ';' after throw value.")?;
        Ok(Stmt::Throw { keyword, value })
    }

    fn break_statement(&mut self) -> Result<Stmt, ParseError> {
        let keyword = self.previous().clone();
        self.consume(TokenType::Semicolon, "Expect ';' after 'break'.")?;
        Ok(Stmt::Break { keyword })
    }

    fn continue_statement(&mut self) -> Result<Stmt, ParseError> {
        let keyword = self.previous().clone();
        self.consume(TokenType::Semicolon, "Expect ';' after 'continue'.")?;
        Ok(Stmt::Continue { keyword })
    }

    fn return_statement(&mut self) -> Result<Stmt, ParseError> {
        let keyword = self.previous().clone();

        let value = if !self.check(&TokenType::Semicolon) {
            Some(self.expression()?)
        } else {
            None
        };

        self.consume(TokenType::Semicolon, "Expect ';' after return value.")?;

        Ok(Stmt::Return { keyword, value })
    }

    fn while_statement(&mut self) -> Result<Stmt, ParseError> {
        self.consume(TokenType::LeftParen, "Expect '(' after 'while'.")?;

        let condition = self.expression()?;

        self.consume(TokenType::RightParen, "Expect ')' after condition.")?;

        let body = Box::new(self.statement()?);

        Ok(Stmt::While { condition, body })
    }

    fn for_statement(&mut self) -> Result<Stmt, ParseError> {
        self.consume(TokenType::LeftParen, "Expect '(' after 'for'.")?;

        if self.check(&TokenType::Var) {
            let mut scan = self.current + 1;
            let mut found_in = false;
            while scan < self.tokens.len()
                && self.tokens[scan].r#type != TokenType::Semicolon
                && self.tokens[scan].r#type != TokenType::RightParen
            {
                if self.tokens[scan].r#type == TokenType::In {
                    found_in = true;
                    break;
                }
                scan += 1;
            }

            if found_in {
                self.consume(TokenType::Var, "Expect 'var'.")?;
                let var_name = self.consume(TokenType::Identifier, "Expect variable name.")?;

                self.consume(TokenType::In, "Expect 'in' keyword.")?;
                let collection = self.expression()?;
                self.consume(TokenType::RightParen, "Expect ')' after for-in clauses.")?;
                let body = Box::new(self.statement()?);

                return Ok(Stmt::ForIn {
                    var_name,
                    collection,
                    body,
                });
            }
        }

        let initializer = if self.match_token(&[TokenType::Semicolon]) {
            None
        } else if self.match_token(&[TokenType::Var]) {
            Some(Box::new(self.var_declaration()?))
        } else {
            Some(Box::new(self.expression_statement()?))
        };

        let condition = if !self.check(&TokenType::Semicolon) {
            Some(self.expression()?)
        } else {
            None
        };
        self.consume(TokenType::Semicolon, "Expect ';' after loop condition.")?;

        let increment = if !self.check(&TokenType::RightParen) {
            Some(self.expression()?)
        } else {
            None
        };
        self.consume(TokenType::RightParen, "Expect ')' after for clauses.")?;

        let body = Box::new(self.statement()?);
        let cond = condition.unwrap_or(Expr::Literal(Literal::Bool(true)));

        Ok(Stmt::For {
            initializer,
            condition: cond,
            increment,
            body,
        })
    }

    fn if_statement(&mut self) -> Result<Stmt, ParseError> {
        self.consume(TokenType::LeftParen, "Expect '(' after 'if'.")?;

        let condition = self.expression()?;

        self.consume(TokenType::RightParen, "Expect ')' after if condition.")?;

        let then_branch = Box::new(self.statement()?);

        let else_branch = if self.match_token(&[TokenType::Else]) {
            Some(Box::new(self.statement()?))
        } else {
            None
        };

        Ok(Stmt::If {
            condition,
            then_branch,
            else_branch,
        })
    }

    fn block(&mut self) -> Result<Vec<Stmt>, ParseError> {
        let mut statements = Vec::new();

        while !self.check(&TokenType::RightBrace) && !self.is_at_end() {
            if let Some(stmt) = self.declaration() {
                statements.push(stmt);
            }
        }

        self.consume(TokenType::RightBrace, "Expect '}' after block.")?;

        Ok(statements)
    }

    fn echo_statement(&mut self) -> Result<Stmt, ParseError> {
        let value = self.expression()?;

        self.consume(TokenType::Semicolon, "Expect ';' after value.")?;

        Ok(Stmt::Echo(value))
    }

    fn expression_statement(&mut self) -> Result<Stmt, ParseError> {
        let expr = self.expression()?;

        self.consume(TokenType::Semicolon, "Expect ';' after expression.")?;

        Ok(Stmt::Expression(expr))
    }

    fn expression(&mut self) -> Result<Expr, ParseError> {
        self.assignment()
    }

    fn assignment(&mut self) -> Result<Expr, ParseError> {
        let first = self.pipeline()?;

        if is_assignable(&first) && self.check(&TokenType::Comma) {
            let mut targets = vec![first];
            while self.match_token(&[TokenType::Comma]) {
                let target = self.pipeline()?;
                if !is_assignable(&target) {
                    return Err(self.error(
                        &self.previous().clone(),
                        "Invalid assignment target in multi-assignment.",
                    ));
                }
                targets.push(target);
            }

            self.consume(
                TokenType::Equal,
                "Expect '=' after target variables in multi-assignment.",
            )?;

            let mut values = vec![self.pipeline()?];
            while self.match_token(&[TokenType::Comma]) {
                values.push(self.pipeline()?);
            }

            let id = self.get_next_id();
            return Ok(Expr::MultiAssign {
                targets,
                values,
                id,
            });
        }

        if self.match_token(&[
            TokenType::Equal,
            TokenType::PlusEqual,
            TokenType::MinusEqual,
            TokenType::StarEqual,
            TokenType::SlashEqual,
            TokenType::PercentEqual,
        ]) {
            let equals_token = self.previous().clone();
            let mut value = self.assignment()?;

            if equals_token.r#type != TokenType::Equal {
                let binary_type = match equals_token.r#type {
                    TokenType::PlusEqual => TokenType::Plus,
                    TokenType::MinusEqual => TokenType::Minus,
                    TokenType::StarEqual => TokenType::Star,
                    TokenType::SlashEqual => TokenType::Slash,
                    TokenType::PercentEqual => TokenType::Percent,
                    _ => unreachable!(),
                };
                let op_lexeme = match equals_token.r#type {
                    TokenType::PlusEqual => "+",
                    TokenType::MinusEqual => "-",
                    TokenType::StarEqual => "*",
                    TokenType::SlashEqual => "/",
                    TokenType::PercentEqual => "%",
                    _ => unreachable!(),
                };
                let binary_op_token =
                    Token::new(binary_type, op_lexeme.to_string(), None, equals_token.line);
                value = Expr::Binary {
                    left: Box::new(first.clone()),
                    operator: binary_op_token,
                    right: Box::new(value),
                };
            }

            if let Expr::Get { object, name } = first {
                return Ok(Expr::Set {
                    object,
                    name,
                    value: Box::new(value),
                });
            }

            if let Expr::Variable {
                name: name_token, ..
            } = first
            {
                let id = self.get_next_id();
                return Ok(Expr::Assign {
                    name: name_token,
                    value: Box::new(value),
                    id,
                });
            }

            if let Expr::Subscript {
                object,
                index,
                paren,
                ..
            } = first
            {
                let id = self.get_next_id();
                return Ok(Expr::SubscriptAssign {
                    object,
                    index,
                    value: Box::new(value),
                    paren,
                    id,
                });
            }

            return Err(self.error(&equals_token, "Invalid assignment target."));
        }

        Ok(first)
    }

    fn ternary(&mut self) -> Result<Expr, ParseError> {
        let expr = self.or()?;

        if self.match_token(&[TokenType::Question]) {
            let then_branch = self.expression()?;
            self.consume(
                TokenType::Colon,
                "Expect ':' after then branch in ternary expression.",
            )?;
            let else_branch = self.expression()?;
            let id = self.get_next_id();
            return Ok(Expr::Ternary {
                condition: Box::new(expr),
                then_branch: Box::new(then_branch),
                else_branch: Box::new(else_branch),
                id,
            });
        }

        Ok(expr)
    }

    fn or(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.and()?;

        while self.match_token(&[TokenType::Or]) {
            let operator = self.previous().clone();

            let right = self.and()?;

            expr = Expr::Logical {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    fn and(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.bitwise_or()?;

        while self.match_token(&[TokenType::And]) {
            let operator = self.previous().clone();

            let right = self.bitwise_or()?;

            expr = Expr::Logical {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    fn bitwise_or(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.bitwise_xor()?;

        while self.match_token(&[TokenType::Pipe]) {
            let operator = self.previous().clone();
            let right = self.bitwise_xor()?;

            expr = Expr::Binary {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    fn bitwise_xor(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.bitwise_and()?;

        while self.match_token(&[TokenType::Caret]) {
            let operator = self.previous().clone();
            let right = self.bitwise_and()?;

            expr = Expr::Binary {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    fn bitwise_and(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.equality()?;

        while self.match_token(&[TokenType::Ampersand]) {
            let operator = self.previous().clone();
            let right = self.equality()?;

            expr = Expr::Binary {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    fn equality(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.comparison()?;

        while self.match_token(&[TokenType::BangEqual, TokenType::EqualEqual]) {
            let operator = self.previous().clone();
            let right = self.comparison()?;

            expr = Expr::Binary {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    fn comparison(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.bitwise_shift()?;

        while self.match_token(&[
            TokenType::Greater,
            TokenType::GreaterEqual,
            TokenType::Less,
            TokenType::LessEqual,
        ]) {
            let operator = self.previous().clone();
            let right = self.bitwise_shift()?;

            expr = Expr::Binary {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    fn bitwise_shift(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.term()?;

        while self.match_token(&[TokenType::LessLess, TokenType::GreaterGreater]) {
            let operator = self.previous().clone();
            let right = self.term()?;

            expr = Expr::Binary {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    fn term(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.factor()?;

        while self.match_token(&[TokenType::Minus, TokenType::Plus]) {
            let operator = self.previous().clone();
            let right = self.factor()?;

            expr = Expr::Binary {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    fn factor(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.unary()?;

        while self.match_token(&[TokenType::Slash, TokenType::Star, TokenType::Percent]) {
            let operator = self.previous().clone();
            let right = self.unary()?;

            expr = Expr::Binary {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    fn call(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.primary()?;

        loop {
            if self.match_token(&[TokenType::LeftParen]) {
                expr = self.finish_call(expr)?;
            } else if self.match_token(&[TokenType::Dot]) {
                let name = self.consume(TokenType::Identifier, "Expect property name.")?;
                expr = Expr::Get {
                    object: Box::new(expr),
                    name,
                };
            } else if self.match_token(&[TokenType::LeftBracket]) {
                let index = if self.match_token(&[TokenType::Colon]) {
                    self.parse_slice(None)?
                } else {
                    let first_expr = self.ternary()?;
                    if self.match_token(&[TokenType::Colon]) {
                        self.parse_slice(Some(first_expr))?
                    } else {
                        first_expr
                    }
                };
                let paren = self.consume(TokenType::RightBracket, "Expect ']' after index.")?;
                let id = self.get_next_id();
                expr = Expr::Subscript {
                    object: Box::new(expr),
                    index: Box::new(index),
                    paren,
                    id,
                };
            } else {
                break;
            }
        }

        Ok(expr)
    }

    fn parse_slice(&mut self, start: Option<Expr>) -> Result<Expr, ParseError> {
        let start_box = start.map(Box::new);

        let end_box = if !self.check(&TokenType::Colon) && !self.check(&TokenType::RightBracket) {
            Some(Box::new(self.ternary()?))
        } else {
            None
        };

        let step_box = if self.match_token(&[TokenType::Colon]) {
            if !self.check(&TokenType::RightBracket) {
                Some(Box::new(self.ternary()?))
            } else {
                None
            }
        } else {
            None
        };

        let id = self.get_next_id();
        Ok(Expr::Slice {
            start: start_box,
            end: end_box,
            step: step_box,
            id,
        })
    }

    fn finish_call(&mut self, callee: Expr) -> Result<Expr, ParseError> {
        let mut arguments = Vec::new();

        if !self.check(&TokenType::RightParen) {
            loop {
                let is_keyword = self.check(&TokenType::Identifier)
                    && self.current + 1 < self.tokens.len()
                    && self.tokens[self.current + 1].r#type == TokenType::Equal;

                if is_keyword {
                    let name =
                        self.consume(TokenType::Identifier, "Expect keyword argument name.")?;
                    self.consume(TokenType::Equal, "Expect '=' after keyword name.")?;
                    let value = self.ternary()?;
                    arguments.push(Argument::Keyword { name, value });
                } else {
                    let value = self.ternary()?;
                    arguments.push(Argument::Positional(value));
                }

                if !self.match_token(&[TokenType::Comma]) {
                    break;
                }
            }
        }

        let paren = self.consume(TokenType::RightParen, "Expect ')' after arguments.")?;

        Ok(Expr::Call {
            callee: Box::new(callee),
            paren,
            arguments,
        })
    }

    fn unary(&mut self) -> Result<Expr, ParseError> {
        if self.match_token(&[TokenType::Bang, TokenType::Minus, TokenType::Tilde]) {
            let operator = self.previous().clone();

            let right = self.unary()?;

            return Ok(Expr::Unary {
                operator,
                right: Box::new(right),
            });
        }

        self.call()
    }

    fn pipeline(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.ternary()?;

        while self.match_token(&[TokenType::PipeGreater]) {
            let pipe_token = self.previous().clone();
            let callee = self.or()?;
            expr = Expr::Call {
                callee: Box::new(callee),
                paren: pipe_token,
                arguments: vec![Argument::Positional(expr)],
            };
        }

        Ok(expr)
    }

    fn primary(&mut self) -> Result<Expr, ParseError> {
        if self.match_token(&[TokenType::False]) {
            return Ok(Expr::Literal(Literal::Bool(false)));
        }

        if self.match_token(&[TokenType::True]) {
            return Ok(Expr::Literal(Literal::Bool(true)));
        }

        if self.match_token(&[TokenType::Nil]) {
            return Ok(Expr::Literal(Literal::Nil));
        }

        if self.match_token(&[TokenType::Fn]) {
            let id = self.get_next_id();
            self.consume(TokenType::LeftParen, "Expect '(' after 'fn'.")?;
            let mut params = Vec::new();
            if !self.check(&TokenType::RightParen) {
                loop {
                    let param_name =
                        if self.check(&TokenType::Identifier) || self.check(&TokenType::This) {
                            self.advance().clone()
                        } else {
                            return Err(self.error(&self.peek().clone(), "Expect parameter name."));
                        };

                    let mut default_value = None;
                    if self.match_token(&[TokenType::Equal]) {
                        default_value = Some(self.expression()?);
                    }
                    params.push(Parameter {
                        name: param_name,
                        default_value,
                    });
                    if !self.match_token(&[TokenType::Comma]) {
                        break;
                    }
                }
            }
            self.consume(TokenType::RightParen, "Expect ')' after parameters.")?;

            self.consume(
                TokenType::LeftBrace,
                "Expect '{' before anonymous function body.",
            )?;
            let body = self.block()?;
            return Ok(Expr::Lambda { params, body, id });
        }

        if self.match_token(&[TokenType::Number, TokenType::String]) {
            let token = self.previous().clone();
            if let Some(lit) = &token.literal {
                match lit {
                    Literal::String(s) => {
                        if s.contains("${") {
                            return self.parse_interpolation(s, &token);
                        } else {
                            return Ok(Expr::Literal(lit.clone()));
                        }
                    }
                    _ => return Ok(Expr::Literal(lit.clone())),
                }
            } else {
                return Err(self.error(&token, "Missing literal value"));
            }
        }

        if self.match_token(&[TokenType::Super]) {
            let keyword = self.previous().clone();
            self.consume(TokenType::Dot, "Expect '.' after 'super'.")?;
            let method = self.consume(TokenType::Identifier, "Expect superclass method name.")?;
            let id = self.get_next_id();
            return Ok(Expr::Super {
                keyword,
                method,
                id,
            });
        }

        if self.match_token(&[TokenType::This]) {
            let id = self.get_next_id();
            return Ok(Expr::This {
                keyword: self.previous().clone(),
                id,
            });
        }

        if self.match_token(&[TokenType::Identifier]) {
            let id = self.get_next_id();
            return Ok(Expr::Variable {
                name: self.previous().clone(),
                id,
            });
        }

        if self.match_token(&[TokenType::LeftBracket]) {
            if self.check(&TokenType::RightBracket) {
                self.advance();
                let id = self.get_next_id();
                return Ok(Expr::List {
                    elements: Vec::new(),
                    id,
                });
            }

            let first_expr = self.ternary()?;

            if self.match_token(&[TokenType::For]) {
                self.consume(TokenType::Var, "Expect 'var' in list comprehension.")?;
                let var_name = self.consume(
                    TokenType::Identifier,
                    "Expect variable name in list comprehension.",
                )?;
                self.consume(TokenType::In, "Expect 'in' in list comprehension.")?;
                let collection = self.expression()?;

                let guard = if self.match_token(&[TokenType::If]) {
                    Some(Box::new(self.expression()?))
                } else {
                    None
                };

                self.consume(
                    TokenType::RightBracket,
                    "Expect ']' after list comprehension.",
                )?;
                let id = self.get_next_id();
                return Ok(Expr::ListComprehension {
                    element: Box::new(first_expr),
                    var_name,
                    collection: Box::new(collection),
                    guard,
                    id,
                });
            }

            let mut elements = vec![first_expr];
            if self.match_token(&[TokenType::Comma]) {
                if !self.check(&TokenType::RightBracket) {
                    loop {
                        elements.push(self.ternary()?);
                        if !self.match_token(&[TokenType::Comma]) {
                            break;
                        }
                    }
                }
            }

            self.consume(TokenType::RightBracket, "Expect ']' after list elements.")?;
            let id = self.get_next_id();
            return Ok(Expr::List { elements, id });
        }

        if self.match_token(&[TokenType::LeftBrace]) {
            let mut entries = Vec::new();
            if !self.check(&TokenType::RightBrace) {
                loop {
                    let key = self.ternary()?;
                    self.consume(TokenType::Colon, "Expect ':' after dictionary key.")?;
                    let value = self.ternary()?;
                    entries.push((key, value));
                    if !self.match_token(&[TokenType::Comma]) {
                        break;
                    }
                }
            }
            self.consume(
                TokenType::RightBrace,
                "Expect '}' after dictionary entries.",
            )?;
            let id = self.get_next_id();
            return Ok(Expr::Dict { entries, id });
        }

        if self.match_token(&[TokenType::LeftParen]) {
            let expr = self.expression()?;

            self.consume(TokenType::RightParen, "Expect ')' after expression.")?;

            return Ok(Expr::Grouping(Box::new(expr)));
        }

        let peek_token = self.peek().clone();
        Err(self.error(&peek_token, "Expect expression."))
    }

    fn parse_interpolation(&mut self, format_str: &str, token: &Token) -> Result<Expr, ParseError> {
        let mut parts = Vec::new();
        let mut chars = format_str.chars().peekable();
        let mut current_literal = String::new();

        while let Some(c) = chars.next() {
            if c == '$' && chars.peek() == Some(&'{') {
                chars.next();

                if !current_literal.is_empty() {
                    parts.push(Expr::Literal(Literal::String(current_literal.clone())));
                    current_literal.clear();
                }

                let mut expr_str = String::new();
                let mut closed = false;

                while let Some(inner_c) = chars.next() {
                    if inner_c == '}' {
                        closed = true;
                        break;
                    }
                    expr_str.push(inner_c);
                }

                if !closed {
                    return Err(self.error(token, "Unterminated interpolation bracket."));
                }

                let scanner = Scanner::new(expr_str, token.line);
                let (tokens, scanner_errors) = scanner.scan_tokens();
                if !scanner_errors.is_empty() {
                    return Err(self.error(token, "Syntax error inside interpolation block."));
                }

                let mut sub_parser = Parser::new(tokens, self.next_id);
                let expr = sub_parser.expression()?;
                self.next_id = sub_parser.get_next_id_counter();

                if !sub_parser.errors.is_empty() {
                    return Err(self.error(token, "Parser error inside interpolation block."));
                }

                parts.push(expr);
            } else {
                current_literal.push(c);
            }
        }

        if !current_literal.is_empty() {
            parts.push(Expr::Literal(Literal::String(current_literal)));
        }

        let id = self.get_next_id();
        Ok(Expr::Interpolate { parts, id })
    }

    fn synchronize(&mut self) {
        self.advance();

        while !self.is_at_end() {
            if self.previous().r#type == TokenType::Semicolon {
                return;
            }

            match self.peek().r#type {
                TokenType::Class
                | TokenType::Fn
                | TokenType::Property
                | TokenType::Var
                | TokenType::For
                | TokenType::If
                | TokenType::While
                | TokenType::Echo
                | TokenType::Return
                | TokenType::Try
                | TokenType::Throw => return,

                _ => {}
            }
            self.advance();
        }
    }

    fn match_token(&mut self, types: &[TokenType]) -> bool {
        for r#type in types {
            if self.check(r#type) {
                self.advance();
                return true;
            }
        }
        false
    }

    fn consume(&mut self, r#type: TokenType, message: &str) -> Result<Token, ParseError> {
        if self.check(&r#type) {
            return Ok(self.advance().clone());
        }

        let peek_token = self.peek().clone();
        Err(self.error(&peek_token, message))
    }

    fn check(&self, r#type: &TokenType) -> bool {
        if self.is_at_end() {
            return false;
        }
        self.peek().r#type == *r#type
    }

    fn advance(&mut self) -> &Token {
        if !self.is_at_end() {
            self.current += 1;
        }
        self.previous()
    }

    fn is_at_end(&self) -> bool {
        self.peek().r#type == TokenType::Eof
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.current]
    }

    fn previous(&self) -> &Token {
        &self.tokens[self.current - 1]
    }

    fn error(&mut self, token: &Token, message: &str) -> ParseError {
        self.errors.push((token.clone(), message.to_string()));
        ParseError
    }
}
