//! Minimal DSL parser for the seed language — a small f64-scalar language
//! that compiles to WASM. Deliberately tiny so its whole contract fits in a
//! prompt and "what this code can touch" is a compile-time-enumerable list.
//!
//! Grammar:
//!   program := stmt* expr EOF          (final bare expression is the return value)
//!   stmt    := "let" ident "=" expr ";"
//!            | ident "=" expr ";"
//!            | "while" expr "{" stmt* "}"
//!            | ident "(" args ")" ";"          (void host-fn call, e.g. out(x,y);)
//!            | "require" expr ";"               (contract: must hold here, else trap)
//!   top level only:
//!            | "ensure" expr ";"                (contract on the return value, named `result`)
//!   expr    := add (("<"|">"|"<="|">="|"=="|"!=") add)?
//!   add     := mul (("+"|"-") mul)*
//!   mul     := unary (("*"|"/") unary)*
//!   unary   := "-" unary | primary
//!   primary := number | ident | ident "(" args ")" | "(" expr ")"
//!            | "if" expr "{" expr "}" "else" ("if" … | "{" expr "}")   (a value: `else` required)
//!
//! All values are f64. Comparisons yield 1.0/0.0 in value position.
//! Date/time helpers (`now`, `today`, `date`, `year`, `month`, `day`,
//! `weekday`, `time`, `hour`, `minute`, `minutes_until`) are expanded into
//! arithmetic after parsing — see `stdlib.rs`; they need no new capability.
//!
//! Errors are written for the model that wrote the code, not only for a
//! human: every parse error carries `line:col`, the offending source line, a
//! caret, and a `hint:` naming the fix (idea borrowed from Vercel's Zero).
//! Contracts (`require` / `ensure`, borrowed from Vera / NanoLang) turn "the
//! cell computed garbage" into "contract #k at line L was violated" — the
//! signal an evolve loop needs to repair a seed without a human reading it.

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Num(f64),
    Ident(String),
    Let,
    While,
    If,
    Else,
    Require,
    Ensure,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Lt,
    Gt,
    Le,
    Ge,
    Eq,
    /// `==`
    EqEq,
    /// `!=`
    NotEq,
    Semi,
    Comma,
    LParen,
    RParen,
    LBrace,
    RBrace,
    Eof,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Lt,
    Gt,
    Le,
    Ge,
    /// `==` — exact f64 equality (1.0 / 0.0 in value position)
    EqEq,
    /// `!=`
    Ne,
}

#[derive(Debug, Clone)]
pub enum Expr {
    Num(f64),
    Var(String),
    Binary(Box<Expr>, BinOp, Box<Expr>),
    /// Host-function call, e.g. `sin(x)`. Resolved against the import table at codegen.
    Call(String, Vec<Expr>),
    /// `if cond { a } else { b }` used as a value: both arms are expressions, `else` is required.
    If(Box<Expr>, Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Let(String, Expr),
    Assign(String, Expr),
    While(Expr, Vec<Stmt>),
    /// Void host-function call statement, e.g. `out(x, y);`
    Call(String, Vec<Expr>),
    /// `if cond { … } else { … }` (the `else` is optional and may chain into `else if`)
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    /// `require cond;` — contract #id (1-based index into `Program::contracts`).
    Require(Expr, u32),
}

/// One `require` / `ensure` clause, as written — so a host that catches the
/// trap can say *which* promise broke, in the seed's own words.
#[derive(Debug, Clone, PartialEq)]
pub struct Contract {
    pub kind: &'static str,
    pub line: usize,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct Program {
    pub stmts: Vec<Stmt>,
    pub ret: Expr,
    /// `ensure cond;` clauses: checked against the return value, bound as `result`.
    pub ensures: Vec<(Expr, u32)>,
    /// Every contract in source order; contract id k is `contracts[k - 1]`.
    pub contracts: Vec<Contract>,
}

impl Program {
    /// Readable explanation of a violated contract id (the value the WASM
    /// module leaves in its exported `violated` global before trapping).
    pub fn explain_violation(&self, id: u32) -> Option<String> {
        let c = self.contracts.get((id as usize).checked_sub(1)?)?;
        Some(format!("contract #{id} violated: {} {} (line {})", c.kind, c.text, c.line))
    }
}

/// `line`, `col` (1-based) of byte offset `at`, plus the text of that line.
fn locate(src: &str, at: usize) -> (usize, usize, &str) {
    let at = at.min(src.len());
    let line_start = src[..at].rfind('\n').map_or(0, |k| k + 1);
    let line_end = src[at..].find('\n').map_or(src.len(), |k| at + k);
    let line = src[..at].matches('\n').count() + 1;
    let col = src[line_start..at].chars().count() + 1;
    (line, col, &src[line_start..line_end])
}

/// A diagnostic aimed at the writer (often a model): position, the line, a
/// caret under the spot, and one concrete fix.
fn diag(src: &str, at: usize, msg: &str, hint: &str) -> String {
    let (line, col, text) = locate(src, at);
    let gutter = line.to_string();
    let pad = " ".repeat(gutter.len());
    let caret = " ".repeat(col - 1);
    let mut out = format!("line {line}, col {col}: {msg}\n{gutter} | {text}\n{pad} | {caret}^");
    if !hint.is_empty() {
        out.push_str("\nhint: ");
        out.push_str(hint);
    }
    out
}

/// The one fix to suggest when `what` was expected.
fn hint_for(what: &str) -> &'static str {
    match what {
        "';'" => "every statement ends with ';' — only the final return expression has none",
        "'='" => "assignments are `name = expr;` and declarations are `let name = expr;`",
        "'{'" => "`while` / `if` bodies must be wrapped in braces: `while cond { … }`",
        "'}'" => "close the block with '}'",
        "')'" => "close the call or group with ')'; separate arguments with ','",
        _ => "",
    }
}

/// Tokens plus the byte offset each one starts at.
fn lex(src: &str) -> Result<(Vec<Tok>, Vec<usize>), String> {
    let b = src.as_bytes();
    let mut toks = Vec::new();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i] as char;
        let at = i;
        let before = toks.len();
        match c {
            ' ' | '\t' | '\r' | '\n' => i += 1,
            '+' => {
                toks.push(Tok::Plus);
                i += 1;
            }
            '-' => {
                toks.push(Tok::Minus);
                i += 1;
            }
            '*' => {
                toks.push(Tok::Star);
                i += 1;
            }
            '%' => {
                toks.push(Tok::Percent);
                i += 1;
            }
            '/' => {
                if i + 1 < b.len() && b[i + 1] == b'/' {
                    while i < b.len() && b[i] != b'\n' {
                        i += 1;
                    }
                } else {
                    toks.push(Tok::Slash);
                    i += 1;
                }
            }
            '<' => {
                if i + 1 < b.len() && b[i + 1] == b'=' {
                    toks.push(Tok::Le);
                    i += 2;
                } else {
                    toks.push(Tok::Lt);
                    i += 1;
                }
            }
            '>' => {
                if i + 1 < b.len() && b[i + 1] == b'=' {
                    toks.push(Tok::Ge);
                    i += 2;
                } else {
                    toks.push(Tok::Gt);
                    i += 1;
                }
            }
            '=' => {
                if i + 1 < b.len() && b[i + 1] == b'=' {
                    toks.push(Tok::EqEq);
                    i += 2;
                } else {
                    toks.push(Tok::Eq);
                    i += 1;
                }
            }
            '!' if i + 1 < b.len() && b[i + 1] == b'=' => {
                toks.push(Tok::NotEq);
                i += 2;
            }
            ';' => {
                toks.push(Tok::Semi);
                i += 1;
            }
            ',' => {
                toks.push(Tok::Comma);
                i += 1;
            }
            '(' => {
                toks.push(Tok::LParen);
                i += 1;
            }
            ')' => {
                toks.push(Tok::RParen);
                i += 1;
            }
            '{' => {
                toks.push(Tok::LBrace);
                i += 1;
            }
            '}' => {
                toks.push(Tok::RBrace);
                i += 1;
            }
            '0'..='9' | '.' => {
                let start = i;
                while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                    i += 1;
                }
                let s = &src[start..i];
                let v: f64 = s.parse().map_err(|_| {
                    diag(src, start, &format!("bad number literal '{s}'"), "write numbers like 1.0, 0.5 or 42")
                })?;
                toks.push(Tok::Num(v));
            }
            'a'..='z' | 'A'..='Z' | '_' => {
                let start = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                let s = &src[start..i];
                toks.push(match s {
                    "let" => Tok::Let,
                    "while" => Tok::While,
                    "if" => Tok::If,
                    "else" => Tok::Else,
                    "require" => Tok::Require,
                    "ensure" => Tok::Ensure,
                    _ => Tok::Ident(s.to_string()),
                });
            }
            _ => {
                let ch = src[i..].chars().next().unwrap_or(c);
                let hint = match ch {
                    '!' | '&' | '|' => "there are no boolean operators: nest `if`s, or multiply truth values (a < b) * (c < d); `!=` is allowed",
                    '[' | ']' => "there are no arrays: use load(i) / store(i, v) when the memory capability is granted",
                    '"' | '\'' => "a cell computes numbers only: show text with the part's label/format (e.g. format \"date\" or \"hhmm\"), dates are day numbers — see date(y, m, d)",
                    _ => "allowed: numbers, names, + - * / %, < > <= >= == !=, = ; , ( ) { }",
                };
                return Err(diag(src, i, &format!("unexpected character '{ch}'"), hint));
            }
        }
        if toks.len() > before {
            spans.push(at);
        }
    }
    toks.push(Tok::Eof);
    spans.push(src.len());
    Ok((toks, spans))
}

struct Parser<'s> {
    src: &'s str,
    toks: Vec<Tok>,
    spans: Vec<usize>,
    pos: usize,
    contracts: Vec<Contract>,
}

impl Parser<'_> {
    /// Diagnostic pointing at the current token.
    fn err(&self, msg: &str, hint: &str) -> String {
        diag(self.src, self.spans[self.pos], msg, hint)
    }
    /// Record a contract whose keyword token sits at `kw_pos`; its text runs
    /// up to (not including) the current token, which is the ';'.
    fn record_contract(&mut self, kind: &'static str, kw_pos: usize) -> u32 {
        let start = self.spans[kw_pos + 1];
        let end = self.spans[self.pos];
        let (line, _, _) = locate(self.src, self.spans[kw_pos]);
        self.contracts.push(Contract { kind, line, text: self.src[start..end].trim().to_string() });
        self.contracts.len() as u32
    }
    /// `kw cond ;` — returns (cond, contract id).
    fn parse_contract(&mut self, kind: &'static str) -> Result<(Expr, u32), String> {
        let kw = self.pos;
        self.advance();
        let cond = self.parse_expr()?;
        if !matches!(self.peek(), Tok::Semi) {
            return Err(self.err(&format!("expected ';', found {:?}", self.peek()), hint_for("';'")));
        }
        let id = self.record_contract(kind, kw);
        self.advance();
        Ok((cond, id))
    }
    fn peek(&self) -> &Tok {
        &self.toks[self.pos]
    }
    fn peek2(&self) -> &Tok {
        self.toks.get(self.pos + 1).unwrap_or(&Tok::Eof)
    }
    fn advance(&mut self) -> Tok {
        let t = self.toks[self.pos].clone();
        if self.pos < self.toks.len() - 1 {
            self.pos += 1;
        }
        t
    }
    fn expect(&mut self, t: &Tok, what: &str) -> Result<(), String> {
        if self.peek() == t {
            self.advance();
            Ok(())
        } else {
            Err(self.err(&format!("expected {what}, found {:?}", self.peek()), hint_for(what)))
        }
    }

    fn parse_program(&mut self) -> Result<Program, String> {
        let mut stmts = Vec::new();
        let mut ensures = Vec::new();
        loop {
            match self.peek() {
                Tok::If => {
                    // `if` opens a statement — or, as the last line, the return value.
                    let save = self.pos;
                    let saved_contracts = self.contracts.len();
                    match self.parse_stmt() {
                        Ok(st) if !matches!(self.peek(), Tok::Eof) => stmts.push(st),
                        stmt_try => {
                            self.pos = save;
                            self.contracts.truncate(saved_contracts);
                            match self.parse_expr() {
                                Ok(e) if matches!(self.peek(), Tok::Eof) => {
                                    return Ok(Program { stmts, ret: e, ensures, contracts: std::mem::take(&mut self.contracts) });
                                }
                                _ => {
                                    // report the statement-form error (the more common intent)
                                    self.pos = save;
                                    self.contracts.truncate(saved_contracts);
                                    return Err(match stmt_try {
                                        Err(e) => e,
                                        Ok(_) => self.err(
                                            "expected a final expression (the return value)",
                                            "end the program with a bare expression and no ';', e.g. `x`",
                                        ),
                                    });
                                }
                            }
                        }
                    }
                }
                Tok::Let | Tok::While | Tok::Require => stmts.push(self.parse_stmt()?),
                Tok::Ensure => ensures.push(self.parse_contract("ensure")?),
                Tok::Ident(_) if matches!(self.peek2(), Tok::Eq) => {
                    stmts.push(self.parse_stmt()?)
                }
                Tok::Eof => {
                    return Err(self.err(
                        "expected a final expression (the return value)",
                        "end the program with a bare expression and no ';', e.g. `x`",
                    ))
                }
                _ => {
                    // Could be a call statement (`out(x, y);`) or the final expression.
                    let e = self.parse_expr()?;
                    if matches!(self.peek(), Tok::Semi) {
                        match e {
                            Expr::Call(name, args) => {
                                self.advance();
                                stmts.push(Stmt::Call(name, args));
                                continue;
                            }
                            _ => return Err(self.err(
                                "only call expressions may be used as statements",
                                "to keep a value write `let name = …;`; if this is the return value, drop the ';' and make it the last line",
                            )),
                        }
                    }
                    if !matches!(self.peek(), Tok::Eof) {
                        return Err(self.err(
                            &format!("unexpected token after final expression: {:?}", self.peek()),
                            "the return expression must be the last thing in the program and have no ';'",
                        ));
                    }
                    return Ok(Program {
                        stmts,
                        ret: e,
                        ensures,
                        contracts: std::mem::take(&mut self.contracts),
                    });
                }
            }
        }
    }

    fn parse_stmt(&mut self) -> Result<Stmt, String> {
        match self.peek().clone() {
            Tok::Let => {
                self.advance();
                let name = match self.advance() {
                    Tok::Ident(s) => s,
                    t => {
                        self.pos -= 1;
                        return Err(self.err(
                            &format!("expected a name after 'let', found {t:?}"),
                            "names start with a letter or '_', e.g. `let total = 0.0;`",
                        ));
                    }
                };
                self.expect(&Tok::Eq, "'='")?;
                let e = self.parse_expr()?;
                self.expect(&Tok::Semi, "';'")?;
                Ok(Stmt::Let(name, e))
            }
            Tok::While => {
                self.advance();
                let cond = self.parse_expr()?;
                let body = self.parse_block()?;
                Ok(Stmt::While(cond, body))
            }
            Tok::If => {
                self.advance();
                let cond = self.parse_expr()?;
                let then_body = self.parse_block()?;
                let else_body = if matches!(self.peek(), Tok::Else) {
                    self.advance();
                    if matches!(self.peek(), Tok::If) {
                        vec![self.parse_stmt()?] // else-if chain
                    } else {
                        self.parse_block()?
                    }
                } else {
                    Vec::new()
                };
                Ok(Stmt::If(cond, then_body, else_body))
            }
            Tok::Require => {
                let (cond, id) = self.parse_contract("require")?;
                Ok(Stmt::Require(cond, id))
            }
            Tok::Ensure => Err(self.err(
                "'ensure' is only allowed at the top level",
                "move it out of the block: `ensure` checks the program's return value (`result`) once, at the end",
            )),
            Tok::Ident(name) => {
                if matches!(self.peek2(), Tok::LParen) {
                    // call statement inside a block, e.g. `out(x, y);`
                    let e = self.parse_expr()?;
                    return match e {
                        Expr::Call(name, args) => {
                            self.expect(&Tok::Semi, "';'")?;
                            Ok(Stmt::Call(name, args))
                        }
                        _ => Err(self.err(
                            "only call expressions may be used as statements",
                            "to keep a value write `let name = …;`",
                        )),
                    };
                }
                self.advance();
                self.expect(&Tok::Eq, "'='")?;
                let e = self.parse_expr()?;
                self.expect(&Tok::Semi, "';'")?;
                Ok(Stmt::Assign(name, e))
            }
            t => Err(self.err(
                &format!("expected a statement, found {t:?}"),
                "statements are: let / assignment / while / if / require / a call like out(x, y);",
            )),
        }
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, String> {
        self.expect(&Tok::LBrace, "'{'")?;
        let mut body = Vec::new();
        while !matches!(self.peek(), Tok::RBrace) {
            if matches!(self.peek(), Tok::Eof) {
                return Err(self.err("unterminated block: missing '}'", hint_for("'}'")));
            }
            body.push(self.parse_stmt()?);
        }
        self.expect(&Tok::RBrace, "'}'")?;
        Ok(body)
    }

    fn parse_expr(&mut self) -> Result<Expr, String> {
        let lhs = self.parse_add()?;
        let op = match self.peek() {
            Tok::Lt => BinOp::Lt,
            Tok::Gt => BinOp::Gt,
            Tok::Le => BinOp::Le,
            Tok::Ge => BinOp::Ge,
            Tok::EqEq => BinOp::EqEq,
            Tok::NotEq => BinOp::Ne,
            _ => return Ok(lhs),
        };
        self.advance();
        let rhs = self.parse_add()?;
        Ok(Expr::Binary(Box::new(lhs), op, Box::new(rhs)))
    }

    fn parse_add(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Tok::Plus => BinOp::Add,
                Tok::Minus => BinOp::Sub,
                _ => return Ok(lhs),
            };
            self.advance();
            let rhs = self.parse_mul()?;
            lhs = Expr::Binary(Box::new(lhs), op, Box::new(rhs));
        }
    }

    fn parse_mul(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Tok::Star => BinOp::Mul,
                Tok::Slash => BinOp::Div,
                Tok::Percent => BinOp::Rem,
                _ => return Ok(lhs),
            };
            self.advance();
            let rhs = self.parse_unary()?;
            lhs = Expr::Binary(Box::new(lhs), op, Box::new(rhs));
        }
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        if matches!(self.peek(), Tok::Minus) {
            self.advance();
            let e = self.parse_unary()?;
            return Ok(Expr::Binary(
                Box::new(Expr::Num(0.0)),
                BinOp::Sub,
                Box::new(e),
            ));
        }
        self.parse_primary()
    }

    /// `if cond { a } else { b }` in value position (the `if` token already consumed).
    /// `else if` chains nest; a missing `else` is an error that says how to fix it.
    fn parse_if_expr(&mut self) -> Result<Expr, String> {
        let cond = self.parse_expr()?;
        let arm = |p: &mut Self| -> Result<Expr, String> {
            p.expect(&Tok::LBrace, "'{'")?;
            let stray = matches!(p.peek(), Tok::Let | Tok::While | Tok::Require);
            let e = if stray { None } else { Some(p.parse_expr()?) };
            if e.is_none() || !matches!(p.peek(), Tok::RBrace) {
                return Err(p.err(
                    "an `if` used as a value holds exactly one expression per arm",
                    "write `if cond { a } else { b }` — no `let` or `;` inside; compute parts with `let` before the `if`",
                ));
            }
            p.advance();
            Ok(e.unwrap_or(Expr::Num(0.0)))
        };
        let then_e = arm(self)?;
        if !matches!(self.peek(), Tok::Else) {
            return Err(self.err(
                "this `if` is used as a value, so it needs an `else`",
                "add the value for the other case: `if a > 100.0 { a * 0.9 } else { a }`",
            ));
        }
        self.advance();
        let else_e = if matches!(self.peek(), Tok::If) {
            self.advance();
            self.parse_if_expr()?
        } else {
            arm(self)?
        };
        Ok(Expr::If(Box::new(cond), Box::new(then_e), Box::new(else_e)))
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        let here = self.pos;
        match self.advance() {
            Tok::Num(v) => Ok(Expr::Num(v)),
            Tok::Ident(s) => {
                if matches!(self.peek(), Tok::LParen) {
                    self.advance(); // consume '('
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Tok::RParen) {
                        loop {
                            args.push(self.parse_expr()?);
                            if matches!(self.peek(), Tok::Comma) {
                                self.advance();
                                continue;
                            }
                            break;
                        }
                    }
                    self.expect(&Tok::RParen, "')'")?;
                    return Ok(Expr::Call(s, args));
                }
                Ok(Expr::Var(s))
            }
            Tok::LParen => {
                let e = self.parse_expr()?;
                self.expect(&Tok::RParen, "')'")?;
                Ok(e)
            }
            Tok::If => self.parse_if_expr(),
            t => {
                self.pos = here;
                Err(self.err(
                    &format!("expected a number, a name or '(', found {t:?}"),
                    "an expression is missing here — e.g. `let x = 0.0;` not `let x = ;`",
                ))
            }
        }
    }
}

pub fn parse(src: &str) -> Result<Program, String> {
    let (toks, spans) = lex(src)?;
    let mut prog = Parser { src, toks, spans, pos: 0, contracts: Vec::new() }.parse_program()?;
    // date/time helpers (now, today, date, year, …) → plain arithmetic: no new capability
    crate::stdlib::expand(&mut prog)?;
    Ok(prog)
}

const NO_CONTRACTS_IN_SHADER: &str = "require/ensure cannot run in the shader lane: a pixel cannot trap — remove the contracts for this lane (they are checked in the WASM and JS lanes)";

/// DSL → GLSL ES 3.00 fragment-shader body (the L4 lane). Same AST as to_js;
/// user identifiers are prefixed `v_` so they can never collide with GLSL
/// keywords/builtins. Value-position comparisons become float(a<b); `%` maps
/// to mod(). Allowed calls: pure math (native), the colour verbs (map to the
/// output colour `_oc`), and the pointer (map to uniforms). Anything else —
/// get/set/disc/fetch/… — is rejected here: a pixel has no memory and no reach.
pub fn to_glsl(prog: &Program) -> Result<String, String> {
    const MATH: [&str; 7] = ["sin", "cos", "min", "max", "abs", "sqrt", "floor"];
    fn expr(e: &Expr, out: &mut String) -> Result<(), String> {
        match e {
            Expr::Num(v) => {
                let mut lit = format!("{v:?}");
                if !lit.contains('.') && !lit.contains('e') { lit.push_str(".0"); }
                out.push_str(&lit);
            }
            Expr::Var(s) => { out.push_str("v_"); out.push_str(s); }
            Expr::Binary(l, op, r) => {
                let cmp = matches!(op, BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge | BinOp::EqEq | BinOp::Ne);
                if cmp { out.push_str("float"); }
                out.push('(');
                if matches!(op, BinOp::Rem) {
                    out.push_str("mod(");
                    expr(l, out)?;
                    out.push(',');
                    expr(r, out)?;
                    out.push(')');
                } else {
                    expr(l, out)?;
                    out.push_str(match op {
                        BinOp::Add => "+", BinOp::Sub => "-", BinOp::Mul => "*",
                        BinOp::Div => "/", BinOp::Rem => unreachable!(),
                        BinOp::Lt => "<", BinOp::Gt => ">", BinOp::Le => "<=", BinOp::Ge => ">=",
                        BinOp::EqEq => "==", BinOp::Ne => "!=",
                    });
                    expr(r, out)?;
                }
                out.push(')');
            }
            Expr::Call(name, args) => {
                match name.as_str() {
                    n if MATH.contains(&n) => {
                        out.push_str(n);
                        out.push('(');
                        for (k, a) in args.iter().enumerate() {
                            if k > 0 { out.push(','); }
                            expr(a, out)?;
                        }
                        out.push(')');
                    }
                    "mx" => out.push_str("uMx"),
                    "my" => out.push_str("uMy"),
                    "down" => out.push_str("uDown"),
                    other => return Err(format!("'{other}' does not exist in the shader fence")),
                }
            }
            Expr::If(c, a, b) => {
                out.push_str("((");
                expr(c, out)?;
                out.push_str(")!=0.0?(");
                expr(a, out)?;
                out.push_str("):(");
                expr(b, out)?;
                out.push_str("))");
            }
        }
        Ok(())
    }
    fn stmts(list: &[Stmt], out: &mut String) -> Result<(), String> {
        for s in list {
            match s {
                Stmt::Let(name, e) => {
                    out.push_str("float v_");
                    out.push_str(name);
                    out.push('=');
                    expr(e, out)?;
                    out.push_str(";\n");
                }
                Stmt::Assign(name, e) => {
                    out.push_str("v_");
                    out.push_str(name);
                    out.push('=');
                    expr(e, out)?;
                    out.push_str(";\n");
                }
                Stmt::While(cond, body) => {
                    out.push_str("while((");
                    expr(cond, out)?;
                    out.push_str(")!=0.0){\n");
                    stmts(body, out)?;
                    out.push_str("}\n");
                }
                Stmt::If(cond, tb, eb) => {
                    out.push_str("if((");
                    expr(cond, out)?;
                    out.push_str(")!=0.0){\n");
                    stmts(tb, out)?;
                    out.push_str("}\n");
                    if !eb.is_empty() {
                        out.push_str("else{\n");
                        stmts(eb, out)?;
                        out.push_str("}\n");
                    }
                }
                Stmt::Call(name, args) => match name.as_str() {
                    // the colour verbs: the only way a pixel speaks
                    "rgb" => {
                        if args.len() != 3 { return Err("rgb needs 3 args".into()); }
                        out.push_str("_oc=vec3(");
                        for (k, a) in args.iter().enumerate() {
                            if k > 0 { out.push(','); }
                            out.push_str("clamp(");
                            expr(a, out)?;
                            out.push_str(",0.0,1.0)");
                        }
                        out.push_str(");\n");
                    }
                    "hsl" => {
                        if args.len() != 3 { return Err("hsl needs 3 args".into()); }
                        out.push_str("_oc=_hsl(");
                        for (k, a) in args.iter().enumerate() {
                            if k > 0 { out.push(','); }
                            expr(a, out)?;
                        }
                        out.push_str(");\n");
                    }
                    "hue" => {
                        if args.len() != 1 { return Err("hue needs 1 arg".into()); }
                        out.push_str("_oc=_hsl(");
                        expr(&args[0], out)?;
                        out.push_str(",0.62,0.62);\n");
                    }
                    other => return Err(format!("'{other}' does not exist in the shader fence")),
                },
                Stmt::Require(..) => return Err(NO_CONTRACTS_IN_SHADER.into()),
            }
        }
        Ok(())
    }
    if !prog.ensures.is_empty() {
        return Err(NO_CONTRACTS_IN_SHADER.into());
    }
    let mut body = String::new();
    stmts(&prog.stmts, &mut body)?;
    // the return value is unused (colour flows through _oc), but it must parse
    let mut ret = String::new();
    expr(&prog.ret, &mut ret)?;
    body.push_str("_unused=");
    body.push_str(&ret);
    body.push_str(";\n");
    Ok(body)
}

/// Transpile the AST to a JS function body (`new Function('n', body)`).
/// Comparisons rely on JS bool→number coercion, matching the DSL's 1.0/0.0.
/// Contracts become `throw new Error("contract #k violated: …")`.
pub fn to_js(prog: &Program) -> String {
    fn expr_js(e: &Expr, out: &mut String) {
        match e {
            Expr::Num(v) => out.push_str(&format!("{v:?}")),
            Expr::Var(s) => out.push_str(s),
            Expr::Binary(l, op, r) => {
                out.push('(');
                expr_js(l, out);
                out.push_str(match op {
                    BinOp::Add => "+",
                    BinOp::Sub => "-",
                    BinOp::Mul => "*",
                    BinOp::Div => "/",
                    BinOp::Rem => "%",
                    BinOp::Lt => "<",
                    BinOp::Gt => ">",
                    BinOp::Le => "<=",
                    BinOp::Ge => ">=",
                    BinOp::EqEq => "===",
                    BinOp::Ne => "!==",
                });
                expr_js(r, out);
                out.push(')');
            }
            Expr::Call(name, args) => {
                // Built-in math functions map to Math.* on the JS side (the DSL has no member access, so there's no name collision).
                match name.as_str() {
                    "min" | "max" | "abs" | "sqrt" | "floor" => {
                        out.push_str("Math.");
                        out.push_str(name);
                    }
                    _ => out.push_str(name),
                }
                out.push('(');
                for (k, a) in args.iter().enumerate() {
                    if k > 0 {
                        out.push(',');
                    }
                    expr_js(a, out);
                }
                out.push(')');
            }
            Expr::If(c, a, b) => {
                out.push_str("((");
                expr_js(c, out);
                out.push_str(")?(");
                expr_js(a, out);
                out.push_str("):(");
                expr_js(b, out);
                out.push_str("))");
            }
        }
    }
    fn contract_js(cond: &Expr, id: u32, prog: &Program, out: &mut String) {
        out.push_str("if(!(");
        expr_js(cond, out);
        out.push_str(")){throw new Error(");
        let msg = prog.explain_violation(id).unwrap_or_default();
        out.push_str(&format!("{msg:?}"));
        out.push_str(");}\n");
    }
    fn stmt_js(s: &Stmt, prog: &Program, out: &mut String) {
        match s {
            Stmt::Let(name, e) => {
                out.push_str("let ");
                out.push_str(name);
                out.push('=');
                expr_js(e, out);
                out.push_str(";\n");
            }
            Stmt::Assign(name, e) => {
                out.push_str(name);
                out.push('=');
                expr_js(e, out);
                out.push_str(";\n");
            }
            Stmt::While(cond, body) => {
                out.push_str("while(");
                expr_js(cond, out);
                out.push_str("){\n");
                for s in body {
                    stmt_js(s, prog, out);
                }
                out.push_str("}\n");
            }
            Stmt::Call(name, args) => {
                expr_js(&Expr::Call(name.clone(), args.clone()), out);
                out.push_str(";\n");
            }
            Stmt::If(cond, then_body, else_body) => {
                out.push_str("if(");
                expr_js(cond, out);
                out.push_str("){\n");
                for s in then_body {
                    stmt_js(s, prog, out);
                }
                out.push('}');
                if !else_body.is_empty() {
                    out.push_str("else{\n");
                    for s in else_body {
                        stmt_js(s, prog, out);
                    }
                    out.push('}');
                }
                out.push('\n');
            }
            Stmt::Require(cond, id) => contract_js(cond, *id, prog, out),
        }
    }
    let mut out = String::new();
    for s in &prog.stmts {
        stmt_js(s, prog, &mut out);
    }
    if prog.ensures.is_empty() {
        out.push_str("return ");
        expr_js(&prog.ret, &mut out);
        out.push(';');
    } else {
        out.push_str("let result=");
        expr_js(&prog.ret, &mut out);
        out.push_str(";\n");
        for (cond, id) in &prog.ensures {
            contract_js(cond, *id, prog, &mut out);
        }
        out.push_str("return result;");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tiny const-evaluator for tests (no variables).
    fn eval_const(e: &Expr) -> f64 {
        match e {
            Expr::Num(v) => *v,
            Expr::Var(_) => panic!("no vars in const test"),
            Expr::Call(name, args) if name == "floor" => eval_const(&args[0]).floor(),
            Expr::Call(_, _) => panic!("no calls in const test"),
            Expr::If(c, a, b) => {
                if eval_const(c) == 0.0 { eval_const(b) } else { eval_const(a) }
            }
            Expr::Binary(l, op, r) => {
                let (a, b) = (eval_const(l), eval_const(r));
                match op {
                    BinOp::Add => a + b,
                    BinOp::Sub => a - b,
                    BinOp::Mul => a * b,
                    BinOp::Div => a / b,
                    BinOp::Rem => a - (a / b).trunc() * b,
                    BinOp::Lt => (a < b) as i32 as f64,
                    BinOp::Gt => (a > b) as i32 as f64,
                    BinOp::Le => (a <= b) as i32 as f64,
                    BinOp::Ge => (a >= b) as i32 as f64,
                    BinOp::EqEq => (a == b) as i32 as f64,
                    BinOp::Ne => (a != b) as i32 as f64,
                }
            }
        }
    }

    #[test]
    fn if_as_a_value_with_else_if_chain() {
        let p = parse("if 150.0 > 100.0 { 1.0 } else if 150.0 > 50.0 { 2.0 } else { 3.0 }").unwrap();
        assert_eq!(eval_const(&p.ret), 1.0);
        let p = parse("let x = if 2.0 == 3.0 { 10.0 } else { 20.0 };\nx").unwrap();
        assert!(matches!(&p.stmts[0], Stmt::Let(_, Expr::If(..))));
        let p = parse("if 4.0 != 4.0 { 1.0 } else { 0.0 }").unwrap();
        assert_eq!(eval_const(&p.ret), 0.0);
    }

    #[test]
    fn if_value_without_else_tells_how_to_fix() {
        let e = parse("let p = if 1.0 > 0.0 { 2.0 };\np").unwrap_err();
        assert!(e.contains("needs an `else`") && e.contains("hint: add the value for the other case"), "{e}");
        let e = parse("let p = if 1.0 > 0.0 { let q = 1.0; q } else { 0.0 };\np").unwrap_err();
        assert!(e.contains("exactly one expression per arm"), "{e}");
    }

    #[test]
    fn if_statement_still_works_before_the_return_value() {
        let p = parse("let a = 1.0;\nif a > 0.0 { a = 2.0; } else { a = 3.0; }\na").unwrap();
        assert!(matches!(&p.stmts[1], Stmt::If(..)));
    }

    #[test]
    fn strings_are_refused_with_a_pointer_to_dates_and_formats() {
        let e = parse("let s = \"hi\";\n0.0").unwrap_err();
        assert!(e.contains("numbers only") && e.contains("date(y, m, d)"), "{e}");
    }

    #[test]
    fn date_helpers_expand_to_plain_math() {
        let p = parse("date(2026.0, 12.0, 25.0) - date(2026.0, 12.0, 1.0)").unwrap();
        assert_eq!(eval_const(&p.ret), 24.0);
        let e = parse("date(2026.0, 12.0)").unwrap_err();
        assert!(e.contains("takes 3 argument"), "{e}");
    }

    #[test]
    fn precedence() {
        let p = parse("1.0 + 2.0 * 3.0").unwrap();
        assert_eq!(eval_const(&p.ret), 7.0);
        let p = parse("(1.0 + 2.0) * 3.0").unwrap();
        assert_eq!(eval_const(&p.ret), 9.0);
        let p = parse("-2.0 * 3.0").unwrap();
        assert_eq!(eval_const(&p.ret), -6.0);
        let p = parse("1.0 < 2.0").unwrap();
        assert_eq!(eval_const(&p.ret), 1.0);
        let p = parse("7.5 % 2.0").unwrap();
        assert_eq!(eval_const(&p.ret), 1.5);
    }

    #[test]
    fn if_else_chain_parses() {
        let src = "let x = 0.0; if n > 2.0 { x = 1.0; } else if n > 1.0 { x = 0.5; } else { x = 0.0; } x";
        let p = parse(src).unwrap();
        assert!(matches!(&p.stmts[1], Stmt::If(_, t, e) if t.len() == 1 && e.len() == 1));
        let js = to_js(&p);
        assert!(js.contains("if((n>2.0))"), "{js}");
        assert!(js.contains("else{"), "{js}");
    }

    #[test]
    fn builtins_transpile_to_math() {
        let js = to_js(&parse("min(max(n, 0.0), abs(sqrt(floor(n))))").unwrap());
        assert!(
            js.contains("Math.min(Math.max(n,0.0),Math.abs(Math.sqrt(Math.floor(n))))"),
            "{js}"
        );
    }

    #[test]
    fn default_kernel_parses() {
        let src = "let sum = 0.0;\nlet i = 0.0;\nwhile i < n {\n sum = sum + i * i - sum / (i + 1.0);\n i = i + 1.0;\n}\nsum";
        let p = parse(src).unwrap();
        assert_eq!(p.stmts.len(), 3);
        assert!(matches!(p.stmts[2], Stmt::While(_, ref body) if body.len() == 2));
        assert!(matches!(p.ret, Expr::Var(ref s) if s == "sum"));
    }

    #[test]
    fn js_transpile_shape() {
        let src = "let x = 1.0; while x < n { x = x * 2.0; } x";
        let js = to_js(&parse(src).unwrap());
        assert!(js.contains("while("));
        assert!(js.trim_end().ends_with("return x;"));
    }

    #[test]
    fn errors() {
        assert!(parse("let x = ;").is_err());
        assert!(parse("").is_err());
        assert!(parse("let x = 1.0; x = 2.0;").is_err()); // no final expression
    }

    #[test]
    fn errors_point_at_the_spot_with_a_fix() {
        let e = parse("let a = 1.0;\nlet b = 2.0\nb").unwrap_err();
        assert!(e.starts_with("line 3, col 1: expected ';'"), "{e}");
        assert!(e.contains("3 | b\n  | ^"), "{e}");
        assert!(e.contains("hint: every statement ends with ';'"), "{e}");

        let e = parse("let x = ;\nx").unwrap_err();
        assert!(e.starts_with("line 1, col 9:"), "{e}");
        assert!(e.contains("hint: an expression is missing"), "{e}");

        let e = parse("let x = 1.0;\nif x > 0.0 && x < 2.0 { x = 0.0; }\nx").unwrap_err();
        assert!(e.starts_with("line 2, col 12: unexpected character '&'"), "{e}");
        assert!(e.contains("no boolean operators"), "{e}");
    }

    #[test]
    fn contracts_parse_and_explain_themselves() {
        let p = parse("require n >= 0.0;\nlet x = n * 2.0;\nensure result >= n;\nx").unwrap();
        assert!(matches!(p.stmts[0], Stmt::Require(_, 1)));
        assert_eq!(p.ensures.len(), 1);
        assert_eq!(p.ensures[0].1, 2);
        assert_eq!(
            p.explain_violation(2).unwrap(),
            "contract #2 violated: ensure result >= n (line 3)"
        );
        assert_eq!(p.explain_violation(0), None);
        assert_eq!(p.explain_violation(3), None);
    }

    #[test]
    fn ensure_inside_a_block_is_rejected_with_a_hint() {
        let e = parse("if n > 0.0 { ensure n > 0.0; }\nn").unwrap_err();
        assert!(e.contains("only allowed at the top level"), "{e}");
    }

    #[test]
    fn contracts_transpile_to_js_throws() {
        let js = to_js(&parse("require n > 0.0;\nensure result < 10.0;\nn + 1.0").unwrap());
        assert!(js.contains("if(!((n>0.0))){throw new Error(\"contract #1 violated: require n > 0.0 (line 1)\");}"), "{js}");
        assert!(js.contains("let result=(n+1.0);"), "{js}");
        assert!(js.trim_end().ends_with("return result;"), "{js}");
    }

    #[test]
    fn contracts_are_refused_by_the_shader_lane_not_dropped() {
        assert!(to_glsl(&parse("require n > 0.0;\nn").unwrap()).unwrap_err().contains("cannot trap"));
        assert!(to_glsl(&parse("ensure result > 0.0;\n1.0").unwrap()).unwrap_err().contains("cannot trap"));
    }
}
