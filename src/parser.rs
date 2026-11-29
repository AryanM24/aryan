//! Recursive-descent parser: tokens -> AST.
//!
//! No semicolons: statements just follow each other. To keep that unambiguous,
//! a `(` call, `[` index, `{` critter literal or a binary `-` must be on the
//! same line as the thing before it.
//!
//! Terse sugar handled here:
//!   * `xs.map(_ * 2)`  - an argument containing `_` becomes a lambda `|a| a * 2`
//!   * `xs |> f(y)`     - pipeline, means `f(xs, y)`
//!   * `x := 5`         - short for `summon x = 5`
//!   * top-level statements become the program (no `spell main()` needed)

use crate::ast::*;
use crate::error::{habit, is_statement_habit, AryanError, Pos};
use crate::lexer::{lex, StrPart, Tok, Token};

type R<T> = Result<T, AryanError>;

pub fn parse(src: &str) -> R<Program> {
    let toks = lex(src, Pos { line: 1, col: 1 })?;
    Parser { toks, i: 0, no_struct: false, in_cond: false }.program()
}

struct Parser {
    toks: Vec<Token>,
    i: usize,
    /// Inside `perhaps cond {` etc. `Name {` must not be read as a critter literal.
    no_struct: bool,
    /// Inside an `if`/`while` condition, a single `=` means "equals".
    in_cond: bool,
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.i].tok
    }
    fn peek_at(&self, n: usize) -> &Tok {
        &self.toks[(self.i + n).min(self.toks.len() - 1)].tok
    }
    fn pos(&self) -> Pos {
        self.toks[self.i].pos
    }
    fn same_line(&self) -> bool {
        self.i > 0 && self.toks[self.i].pos.line == self.toks[self.i - 1].pos.line
    }
    fn advance(&mut self) -> Tok {
        let t = self.toks[self.i].tok.clone();
        if self.i < self.toks.len() - 1 {
            self.i += 1;
        }
        t
    }
    fn at(&self, t: &Tok) -> bool {
        self.peek() == t
    }
    fn eat(&mut self, t: &Tok) -> bool {
        if self.at(t) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn expect(&mut self, t: Tok, ctx: &str) -> R<Pos> {
        if self.at(&t) {
            let p = self.pos();
            self.advance();
            Ok(p)
        } else {
            let ctx = if ctx.is_empty() { String::new() } else { format!(" {ctx}") };
            Err(AryanError::new(
                format!("expected {}{ctx}, found {}", t.describe(), self.peek().describe()),
                self.pos(),
            ))
        }
    }
    fn ident(&mut self, ctx: &str) -> R<(String, Pos)> {
        let pos = self.pos();
        match self.peek().clone() {
            Tok::Ident(s) => {
                self.advance();
                Ok((s, pos))
            }
            other => {
                let mut e = AryanError::new(format!("expected a name {ctx}, found {}", other.describe()), pos);
                if other.is_keyword() {
                    e = e.hint(format!("`{}` is a magic word in aryan and can't be used as a name", other.symbol()));
                }
                Err(e)
            }
        }
    }
    fn habit_error(&self, word: &str, pos: Pos) -> AryanError {
        AryanError::new(format!("`{word}` isn't aryan"), pos).hint(habit(word).unwrap_or(""))
    }

    // ---------- top level ----------

    fn program(&mut self) -> R<Program> {
        let mut prog = Program::default();
        loop {
            match self.peek() {
                Tok::Eof => break,
                Tok::Spell if matches!(self.peek_at(1), Tok::Ident(_)) => prog.funcs.push(self.func()?),
                Tok::Critter => prog.structs.push(self.critter()?),
                _ => prog.script.push(self.stmt()?),
            }
        }
        Ok(prog)
    }

    fn critter(&mut self) -> R<StructDef> {
        self.expect(Tok::Critter, "")?;
        let (name, pos) = self.ident("for the critter")?;
        let open = self.expect(Tok::LBrace, "to start the critter's fields")?;
        let mut fields = Vec::new();
        while !self.at(&Tok::RBrace) {
            if self.at(&Tok::Eof) {
                return Err(AryanError::new("this critter never closes - missing `}`", open));
            }
            let (fname, fpos) = self.ident("for a field")?;
            self.expect(Tok::Colon, "after the field name")
                .map_err(|e| e.hint(format!("fields need a type, like `{fname}: int`")))?;
            let ty = self.ty()?;
            fields.push(Field { name: fname, ty, pos: fpos });
            self.eat(&Tok::Comma);
        }
        self.advance();
        Ok(StructDef { name, fields, pos })
    }

    fn func(&mut self) -> R<Func> {
        self.expect(Tok::Spell, "")?;
        let (name, pos) = self.ident("for the spell")?;
        let mut params = Vec::new();
        if self.eat(&Tok::LParen) {
            while !self.at(&Tok::RParen) {
                let (pname, ppos) = self.ident("for an ingredient")?;
                self.expect(Tok::Colon, "after the ingredient name")
                    .map_err(|e| e.hint(format!("every ingredient needs a type, like `{pname}: int`")))?;
                let ty = self.ty()?;
                params.push(Field { name: pname, ty, pos: ppos });
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
            self.expect(Tok::RParen, "to close the ingredient list")?;
        }
        let ret = if self.eat(&Tok::Arrow) { Some(self.ty()?) } else { None };
        let arrow = self.at(&Tok::FatArrow) || self.at(&Tok::Assign);
        let body = if arrow {
            let p = self.pos();
            self.advance();
            vec![Stmt::Yeet(Some(self.expr()?), p)]
        } else {
            self.block()?
        };
        Ok(Func { name, params, ret, body, pos, arrow })
    }

    fn ty(&mut self) -> R<TypeExpr> {
        let pos = self.pos();
        match self.peek().clone() {
            Tok::Question => {
                self.advance();
                Ok(TypeExpr::Opt(Box::new(self.ty()?)))
            }
            Tok::Bang => {
                self.advance();
                // `-> ! {` starts a block, but `!{str: int}` is a map type
                let map_type = self.at(&Tok::LBrace) && matches!(self.peek_at(2), Tok::Colon);
                let has_inner = (matches!(self.peek(), Tok::Ident(_) | Tok::Question | Tok::Bang | Tok::LBracket | Tok::Spell) || map_type)
                    && self.same_line();
                Ok(TypeExpr::Res(if has_inner { Some(Box::new(self.ty()?)) } else { None }))
            }
            Tok::LBracket => {
                self.advance();
                let t = self.ty()?;
                self.expect(Tok::RBracket, "to close the list type")?;
                Ok(TypeExpr::List(Box::new(t)))
            }
            Tok::LBrace => {
                self.advance();
                let k = self.ty()?;
                self.expect(Tok::Colon, "in the map type").map_err(|e| e.hint("map types look like `{str: int}`"))?;
                let v = self.ty()?;
                self.expect(Tok::RBrace, "to close the map type")?;
                Ok(TypeExpr::Map(Box::new(k), Box::new(v)))
            }
            Tok::Spell => {
                self.advance();
                self.expect(Tok::LParen, "for the spell type")?;
                let mut ps = vec![];
                while !self.at(&Tok::RParen) {
                    ps.push(self.ty()?);
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(Tok::RParen, "")?;
                let ret = if self.eat(&Tok::Arrow) { Some(Box::new(self.ty()?)) } else { None };
                Ok(TypeExpr::Fn(ps, ret))
            }
            Tok::Ident(n) => {
                self.advance();
                if n == "fn" {
                    return Err(AryanError::new("spell types are written `spell(int) -> int`", pos));
                }
                Ok(TypeExpr::Named(n, pos))
            }
            other => Err(AryanError::new(format!("expected a type, found {}", other.describe()), pos)
                .hint("types look like `int`, `float`, `bool`, `str`, `[int]`, `{str: int}`, `?int`, `!int`")),
        }
    }

    // ---------- statements ----------

    /// Column where the line holding token `idx` starts (its indentation).
    fn line_indent(&self, idx: usize) -> usize {
        let line = self.toks[idx].pos.line;
        let mut j = idx;
        while j > 0 && self.toks[j - 1].pos.line == line {
            j -= 1;
        }
        self.toks[j].pos.col
    }

    /// `if x: say "hi"` or `if x:` followed by indented lines, like Python.
    fn colon_block(&mut self) -> R<Block> {
        let colon = self.pos();
        let indent = self.line_indent(self.i);
        self.advance();
        let (saved, saved_cond) = (self.no_struct, self.in_cond);
        self.no_struct = false;
        self.in_cond = false;
        let mut stmts = Vec::new();
        if self.same_line() && !self.at(&Tok::Eof) {
            stmts.push(self.stmt()?);
        } else {
            while !self.at(&Tok::Eof) && self.pos().col > indent {
                stmts.push(self.stmt()?);
            }
            if stmts.is_empty() {
                return Err(AryanError::new("expected an indented block after `:`", colon)
                    .hint("put the code on the same line, or on the next lines indented a bit more"));
            }
        }
        self.no_struct = saved;
        self.in_cond = saved_cond;
        Ok(stmts)
    }

    fn block(&mut self) -> R<Block> {
        if self.at(&Tok::Colon) {
            return self.colon_block();
        }
        let open = self.expect(Tok::LBrace, "to start a block")
            .map_err(|e| e.hint("start the block with `:` (then indent the lines) or with `{`"))?;
        let (saved, saved_cond) = (self.no_struct, self.in_cond);
        self.no_struct = false;
        self.in_cond = false;
        let mut stmts = Vec::new();
        while !self.at(&Tok::RBrace) {
            if self.at(&Tok::Eof) {
                return Err(AryanError::new("this block never closes - missing `}`", open));
            }
            stmts.push(self.stmt()?);
        }
        self.advance();
        self.no_struct = saved;
        self.in_cond = saved_cond;
        Ok(stmts)
    }

    /// An expression where `Name {` is a block, not a critter literal.
    fn cond(&mut self) -> R<Expr> {
        let (saved, saved_cond) = (self.no_struct, self.in_cond);
        self.no_struct = true;
        self.in_cond = true;
        let e = self.expr();
        self.no_struct = saved;
        self.in_cond = saved_cond;
        e
    }

    fn stmt(&mut self) -> R<Stmt> {
        let pos = self.pos();
        match self.peek().clone() {
            Tok::Summon | Tok::Brew => {
                let mutable = matches!(self.advance(), Tok::Brew);
                let (name, npos) = self.ident("to summon")?;
                let ty = if self.eat(&Tok::Colon) { Some(self.ty()?) } else { None };
                if !self.eat(&Tok::Assign) && !self.eat(&Tok::ColonEq) {
                    return Err(AryanError::new(format!("expected `=`, found {}", self.peek().describe()), self.pos())
                        .hint(format!("give it a value: `summon {name} = ...`")));
                }
                let value = self.expr()?;
                Ok(Stmt::Let { name, mutable, ty, value, pos: npos })
            }
            // `x: [int] = []` declares a changeable variable with a type
            Tok::Ident(name) if matches!(self.peek_at(1), Tok::Colon) => {
                self.advance();
                self.advance();
                let ty = Some(self.ty()?);
                self.expect(Tok::Assign, "after the type").map_err(|e| e.hint(format!("give it a value: `{name}: int = 0`")))?;
                let value = self.expr()?;
                Ok(Stmt::Let { name, mutable: true, ty, value, pos })
            }
            // `repeat 3 times: say "hi"`
            Tok::Ident(w) if w == "repeat" && !matches!(self.peek_at(1), Tok::LParen) => {
                self.advance();
                let count = self.cond()?;
                if matches!(self.peek(), Tok::Ident(t) if t == "times") {
                    self.advance();
                }
                let body = self.block()?;
                let zero = Expr { kind: ExprKind::Int(0), pos };
                let iter = Expr { kind: ExprKind::Range(Some(Box::new(zero)), Some(Box::new(count)), false), pos };
                Ok(Stmt::For { var: "__repeat".into(), var2: None, iter, body })
            }
            Tok::Ident(name) if matches!(self.peek_at(1), Tok::ColonEq) => {
                self.advance();
                self.advance();
                let value = self.expr()?;
                Ok(Stmt::Let { name, mutable: false, ty: None, value, pos })
            }
            Tok::Yeet => {
                self.advance();
                let has_value = !matches!(self.peek(), Tok::RBrace | Tok::Eof) && self.same_line();
                Ok(Stmt::Yeet(if has_value { Some(self.expr()?) } else { None }, pos))
            }
            Tok::Oops => {
                self.advance();
                Ok(Stmt::Oops(self.expr()?, pos))
            }
            Tok::Perhaps => self.if_stmt(),
            Tok::Elif => Err(AryanError::new("`elif` needs an `if` before it", pos)),
            Tok::Spin => {
                self.advance();
                let cond = self.cond()?;
                let body = self.block()?;
                Ok(Stmt::While { cond, body })
            }
            Tok::Chant => {
                self.advance();
                let (var, _) = self.ident("for the chant variable")?;
                let var2 = if self.eat(&Tok::Comma) { Some(self.ident("for the second chant variable")?.0) } else { None };
                self.expect(Tok::In, "after the chant variable")
                    .map_err(|e| e.hint("like `chant i in 0..10 { }` or `chant x in xs { }`"))?;
                let iter = self.cond()?;
                let body = self.block()?;
                Ok(Stmt::For { var, var2, iter, body })
            }
            Tok::Bail => {
                self.advance();
                Ok(Stmt::Break(pos))
            }
            Tok::Skip => {
                self.advance();
                Ok(Stmt::Continue(pos))
            }
            Tok::Peek => {
                self.advance();
                let (name, _) = self.ident("to peek into")?;
                self.expect(Tok::Assign, "")
                    .map_err(|e| e.hint("like `peek v = maybe_value { ... } otherwise { ... }`"))?;
                let value = self.cond()?;
                let then = self.block()?;
                let (err_name, els) = if self.eat(&Tok::Otherwise) {
                    let en = if matches!(self.peek(), Tok::Ident(_)) { Some(self.ident("")?.0) } else { None };
                    (en, Some(self.block()?))
                } else {
                    (None, None)
                };
                Ok(Stmt::Peek { name, value, then, err_name, els, pos })
            }
            Tok::Spell => Err(AryanError::new("spells can only be defined at the top level", pos)
                .hint("for a little inline spell use a lambda: `f := |x: int| x * 2`")),
            // `let x = 5` / `var x = 5`: a habit from another language (but `var = 7` is a fine name)
            Tok::Ident(w) if is_statement_habit(&w) && matches!(self.peek_at(1), Tok::Ident(_)) => Err(self.habit_error(&w, pos)),
            _ => {
                let target = self.expr()?;
                let op = match self.peek() {
                    Tok::Assign => Some(None),
                    Tok::PlusEq => Some(Some(BinOp::Add)),
                    Tok::MinusEq => Some(Some(BinOp::Sub)),
                    Tok::StarEq => Some(Some(BinOp::Mul)),
                    Tok::SlashEq => Some(Some(BinOp::Div)),
                    Tok::PercentEq => Some(Some(BinOp::Mod)),
                    _ => None,
                };
                match op {
                    Some(op) => {
                        let p = self.pos();
                        self.advance();
                        let value = self.expr()?;
                        Ok(Stmt::Assign { target, op, value, pos: p })
                    }
                    None => Ok(Stmt::Expr(target)),
                }
            }
        }
    }

    fn if_stmt(&mut self) -> R<Stmt> {
        // `if` / `perhaps` or `elif`
        self.advance();
        let cond = self.cond()?;
        let then = self.block()?;
        let els = if self.at(&Tok::Elif) {
            Some(vec![self.if_stmt()?])
        } else if self.eat(&Tok::Otherwise) {
            if self.at(&Tok::Perhaps) {
                Some(vec![self.if_stmt()?])
            } else {
                Some(self.block()?)
            }
        } else {
            None
        };
        Ok(Stmt::If { cond, then, els })
    }

    // ---------- expressions ----------
    // precedence (low -> high):
    //   |>   ?:   or   and   not   comparisons/in   ??   ..   + - ++   * / %   unary   ^   postfix

    fn expr(&mut self) -> R<Expr> {
        let mut l = self.ternary()?;
        while self.at(&Tok::PipeGt) {
            let pos = self.pos();
            self.advance();
            let r = self.postfix()?;
            l = match r.kind {
                ExprKind::Call(name, mut args) => {
                    args.insert(0, l);
                    Expr { kind: ExprKind::Call(name, args), pos: r.pos }
                }
                ExprKind::Var(name) => Expr { kind: ExprKind::Call(name, vec![l]), pos: r.pos },
                _ => {
                    return Err(AryanError::new("the right side of `|>` must be a spell, like `|> sum` or `|> take(3)`", pos))
                }
            };
        }
        Ok(l)
    }

    fn ternary(&mut self) -> R<Expr> {
        let c = self.bin_level(0)?;
        if self.at(&Tok::Question) {
            let pos = self.pos();
            self.advance();
            let a = self.ternary()?;
            self.expect(Tok::Colon, "in `cond ? a : b`")?;
            let b = self.ternary()?;
            return Ok(Expr { kind: ExprKind::Ternary(Box::new(c), Box::new(a), Box::new(b)), pos });
        }
        Ok(c)
    }

    /// `a ?? b` binds tighter than comparisons, so `x ?? 0 > 2` is `(x ?? 0) > 2`
    fn coalesce(&mut self) -> R<Expr> {
        let l = self.bin_level(3)?;
        if self.at(&Tok::QQ) {
            let pos = self.pos();
            self.advance();
            let r = self.coalesce()?; // right-associative
            return Ok(Expr { kind: ExprKind::Default(Box::new(l), Box::new(r)), pos });
        }
        Ok(l)
    }

    fn range_end_missing(&self) -> bool {
        matches!(self.peek(), Tok::RBracket | Tok::RParen | Tok::Comma | Tok::Eof)
    }

    fn bin_level(&mut self, level: u8) -> R<Expr> {
        if level == 6 {
            return self.unary();
        }
        if level == 3 {
            // ranges: a..b, a..=b (non-associative)
            let l = self.bin_level(4)?;
            // `1 to 10` is the same as `1..=10`
            if matches!(self.peek(), Tok::Ident(t) if t == "to") && self.same_line() {
                let pos = self.pos();
                self.advance();
                let end = self.bin_level(4)?;
                return Ok(Expr { kind: ExprKind::Range(Some(Box::new(l)), Some(Box::new(end)), true), pos });
            }
            if matches!(self.peek(), Tok::DotDot | Tok::DotDotEq) {
                let pos = self.pos();
                let inclusive = matches!(self.advance(), Tok::DotDotEq);
                let end = if self.range_end_missing() { None } else { Some(Box::new(self.bin_level(4)?)) };
                return Ok(Expr { kind: ExprKind::Range(Some(Box::new(l)), end, inclusive), pos });
            }
            return Ok(l);
        }
        // `not` sits between `and` and comparisons, so `not a == b` is `not (a == b)`
        if level == 2 && self.at(&Tok::Not) {
            let pos = self.pos();
            self.advance();
            let e = self.bin_level(2)?;
            return Ok(Expr { kind: ExprKind::Unary(UnOp::Not, Box::new(e)), pos });
        }
        let next = |p: &mut Self| if level == 2 { p.coalesce() } else { p.bin_level(level + 1) };
        let mut l = next(self)?;
        loop {
            use BinOp::*;
            // `x is 5`, `x is not 5`
            if level == 2 && self.at(&Tok::Is) {
                let pos = self.pos();
                self.advance();
                let op = if self.eat(&Tok::Not) { Ne } else { Eq };
                let r = next(self)?;
                l = Expr { kind: ExprKind::Binary(op, Box::new(l), Box::new(r)), pos };
                continue;
            }
            let op = match (level, self.peek()) {
                // inside a condition, `if x = 5:` can only mean "equals"
                (2, Tok::Assign) if self.in_cond => Eq,
                (0, Tok::Or) => Or,
                (1, Tok::And) => And,
                (2, Tok::EqEq) => Eq,
                (2, Tok::NotEq) => Ne,
                (2, Tok::Lt) => Lt,
                (2, Tok::Le) => Le,
                (2, Tok::Gt) => Gt,
                (2, Tok::Ge) => Ge,
                (2, Tok::In) => In,
                (4, Tok::Plus) => Add,
                (4, Tok::PlusPlus) => Concat,
                (4, Tok::Minus) if self.same_line() => Sub,
                (5, Tok::Star) => Mul,
                (5, Tok::Slash) => Div,
                (5, Tok::Percent) => Mod,
                _ => break,
            };
            let pos = self.pos();
            self.advance();
            let r = next(self)?;
            l = Expr { kind: ExprKind::Binary(op, Box::new(l), Box::new(r)), pos };
        }
        Ok(l)
    }

    fn unary(&mut self) -> R<Expr> {
        let pos = self.pos();
        let kind = match self.peek() {
            Tok::Minus => {
                self.advance();
                ExprKind::Unary(UnOp::Neg, Box::new(self.unary()?))
            }
            Tok::Not => {
                self.advance();
                ExprKind::Unary(UnOp::Not, Box::new(self.unary()?))
            }
            Tok::Try => {
                self.advance();
                ExprKind::Try(Box::new(self.unary()?))
            }
            Tok::Bang => {
                return Err(AryanError::new("aryan writes `not` instead of `!`", pos)
                    .hint("`!` is only for result types like `!int`"))
            }
            _ => return self.power(),
        };
        Ok(Expr { kind, pos })
    }

    fn power(&mut self) -> R<Expr> {
        let base = self.postfix()?;
        if self.at(&Tok::Caret) {
            let pos = self.pos();
            self.advance();
            let exp = self.unary()?; // right-associative: 2^3^2 == 2^(3^2)
            return Ok(Expr { kind: ExprKind::Binary(BinOp::Pow, Box::new(base), Box::new(exp)), pos });
        }
        Ok(base)
    }

    fn postfix(&mut self) -> R<Expr> {
        let mut e = self.primary()?;
        loop {
            if self.at(&Tok::Dot) {
                self.advance();
                let (name, npos) = self.ident("after `.`")?;
                e = if self.at(&Tok::LParen) && self.same_line() {
                    Expr { kind: ExprKind::Method(Box::new(e), name, self.args()?), pos: npos }
                } else {
                    Expr { kind: ExprKind::Field(Box::new(e), name), pos: npos }
                };
            } else if self.at(&Tok::LBracket) && self.same_line() {
                let pos = self.pos();
                self.advance();
                let saved = self.no_struct;
                self.no_struct = false;
                let idx = if matches!(self.peek(), Tok::DotDot | Tok::DotDotEq) {
                    let rpos = self.pos();
                    let inclusive = matches!(self.advance(), Tok::DotDotEq);
                    let end = if self.range_end_missing() { None } else { Some(Box::new(self.bin_level(4)?)) };
                    Expr { kind: ExprKind::Range(None, end, inclusive), pos: rpos }
                } else {
                    self.expr()?
                };
                self.no_struct = saved;
                self.expect(Tok::RBracket, "to close the `[`")?;
                e = Expr { kind: ExprKind::Index(Box::new(e), Box::new(idx)), pos };
            } else {
                break;
            }
        }
        Ok(e)
    }

    fn primary(&mut self) -> R<Expr> {
        let pos = self.pos();
        let kind = match self.advance() {
            Tok::Int(n) => ExprKind::Int(n),
            Tok::Float(f) => ExprKind::Float(f),
            Tok::Yep => ExprKind::Bool(true),
            Tok::Nope => ExprKind::Bool(false),
            Tok::Nothing => ExprKind::Nothing,
            Tok::Str(parts) => ExprKind::Str(self.interp(parts)?),
            Tok::Ident(name) => {
                let command = matches!(name.as_str(), "say" | "shout" | "whisper" | "print" | "ask");
                // a space after the name: `say (1 + 2) * 3` prints 9, `say(1)` is a normal call
                let spaced = self.pos().col > pos.col + name.chars().count();
                let glued_minus = self.at(&Tok::Minus) && self.toks[self.i + 1].pos.col == self.pos().col + 1;
                let starts_value = match self.peek() {
                    Tok::Str(_) | Tok::Int(_) | Tok::Float(_) | Tok::Ident(_) | Tok::Yep | Tok::Nope | Tok::Nothing
                    | Tok::LBracket | Tok::LBrace | Tok::Not | Tok::Pipe => true,
                    Tok::LParen => spaced,
                    Tok::Minus => spaced && glued_minus,
                    _ => false,
                };
                if command && starts_value && self.same_line() {
                    // each argument is a full expression, so `say xs |> sum` works
                    let mut args = vec![self.expr()?];
                    while self.at(&Tok::Comma) && self.same_line() {
                        self.advance();
                        args.push(self.expr()?);
                    }
                    ExprKind::Call(name, args)
                } else if self.at(&Tok::LParen) && self.same_line() {
                    ExprKind::Call(name, self.args()?)
                } else if self.at(&Tok::LBrace)
                    && self.same_line()
                    && !self.no_struct
                    && name.starts_with(|c: char| c.is_ascii_uppercase())
                {
                    ExprKind::StructLit(name, self.struct_fields()?)
                } else {
                    ExprKind::Var(name)
                }
            }
            Tok::LParen => {
                let (saved, saved_cond) = (self.no_struct, self.in_cond);
                self.no_struct = false;
                self.in_cond = true;
                let e = self.expr()?;
                self.no_struct = saved;
                self.in_cond = saved_cond;
                self.expect(Tok::RParen, "to close the `(`")?;
                return Ok(e);
            }
            Tok::LBracket => {
                let saved = self.no_struct;
                self.no_struct = false;
                let mut items = vec![];
                while !self.at(&Tok::RBracket) {
                    items.push(self.expr()?);
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(Tok::RBracket, "to close the list")?;
                self.no_struct = saved;
                ExprKind::List(items)
            }
            Tok::LBrace => {
                let saved = self.no_struct;
                self.no_struct = false;
                let mut pairs = vec![];
                while !self.at(&Tok::RBrace) {
                    let k = self.expr()?;
                    self.expect(Tok::Colon, "between a map key and its value")?;
                    let v = self.expr()?;
                    pairs.push((k, v));
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(Tok::RBrace, "to close the map")?;
                self.no_struct = saved;
                ExprKind::MapLit(pairs)
            }
            Tok::Pipe => {
                let mut params = vec![];
                while !self.at(&Tok::Pipe) {
                    let (name, ppos) = self.ident("for a lambda ingredient")?;
                    let ty = if self.eat(&Tok::Colon) { Some(self.ty()?) } else { None };
                    params.push(Param { name, ty, pos: ppos });
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(Tok::Pipe, "to close the lambda's ingredients")?;
                let saved = self.no_struct;
                self.no_struct = false;
                let body = self.ternary()?;
                self.no_struct = saved;
                ExprKind::Lambda(params, Box::new(body))
            }
            other => {
                let e = AryanError::new(format!("expected a value, found {}", other.describe()), pos);
                return Err(if other == Tok::PipeGt {
                    e.hint("`|>` goes between a value and a spell: `xs |> sum`")
                } else {
                    e
                });
            }
        };
        Ok(Expr { kind, pos })
    }

    fn args(&mut self) -> R<Vec<Expr>> {
        self.expect(Tok::LParen, "")?;
        let (saved, saved_cond) = (self.no_struct, self.in_cond);
        self.no_struct = false;
        // nothing can be assigned inside an argument list, so `xs.filter(_ = 3)` means equals
        self.in_cond = true;
        let mut v = Vec::new();
        while !self.at(&Tok::RParen) {
            let mut arg = self.expr()?;
            // `_` placeholders: `xs.map(_ * 2)` == `xs.map(|a| a * 2)`
            if !matches!(&arg.kind, ExprKind::Var(n) if n == "_") {
                let mut n = 0;
                rename_placeholders(&mut arg, &mut n);
                if n > 0 {
                    let params = (1..=n).map(|i| Param { name: format!("__p{i}"), ty: None, pos: arg.pos }).collect();
                    arg = Expr { pos: arg.pos, kind: ExprKind::Lambda(params, Box::new(arg)) };
                }
            }
            v.push(arg);
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.expect(Tok::RParen, "to close the argument list")?;
        self.no_struct = saved;
        self.in_cond = saved_cond;
        Ok(v)
    }

    fn struct_fields(&mut self) -> R<Vec<(String, Expr, Pos)>> {
        let open = self.expect(Tok::LBrace, "")?;
        let mut v = Vec::new();
        while !self.at(&Tok::RBrace) {
            if self.at(&Tok::Eof) {
                return Err(AryanError::new("this critter literal never closes - missing `}`", open));
            }
            let (name, pos) = self.ident("for a field")?;
            let value = if self.eat(&Tok::Colon) {
                self.expr()?
            } else {
                // shorthand: `Point { x, y }` == `Point { x: x, y: y }`
                Expr { kind: ExprKind::Var(name.clone()), pos }
            };
            v.push((name, value, pos));
            self.eat(&Tok::Comma);
        }
        self.advance();
        Ok(v)
    }

    fn interp(&mut self, parts: Vec<StrPart>) -> R<Vec<InterpPart>> {
        parts
            .into_iter()
            .map(|p| match p {
                StrPart::Lit(s) => Ok(InterpPart::Lit(s)),
                StrPart::Code(code, pos) => {
                    let toks = lex(&code, pos)?;
                    let mut sub = Parser { toks, i: 0, no_struct: false, in_cond: false };
                    let e = sub.expr()?;
                    if !sub.at(&Tok::Eof) {
                        return Err(AryanError::new(
                            format!("unexpected {} inside `{{...}}`", sub.peek().describe()),
                            sub.pos(),
                        ));
                    }
                    Ok(InterpPart::Expr(e))
                }
            })
            .collect()
    }
}

/// Renames each free `_` (left to right) to `__p1`, `__p2`, ... and counts them.
/// Doesn't look inside nested lambdas: they have their own placeholders.
fn rename_placeholders(e: &mut Expr, n: &mut usize) {
    let mut go = |e: &mut Expr| rename_placeholders(e, n);
    match &mut e.kind {
        ExprKind::Var(name) if name == "_" => {
            *n += 1;
            *name = format!("__p{n}");
        }
        ExprKind::Call(_, args) => args.iter_mut().for_each(go),
        ExprKind::Method(r, _, args) => {
            go(r);
            args.iter_mut().for_each(go);
        }
        ExprKind::Field(b, _) | ExprKind::Unary(_, b) | ExprKind::Try(b) => go(b),
        ExprKind::StructLit(_, fs) => fs.iter_mut().for_each(|(_, v, _)| go(v)),
        ExprKind::List(xs) => xs.iter_mut().for_each(go),
        ExprKind::MapLit(ps) => ps.iter_mut().for_each(|(k, v)| {
            go(k);
            go(v)
        }),
        ExprKind::Index(a, b) | ExprKind::Binary(_, a, b) | ExprKind::Default(a, b) => {
            go(a);
            go(b)
        }
        ExprKind::Range(a, b, _) => {
            if let Some(a) = a {
                go(a)
            }
            if let Some(b) = b {
                go(b)
            }
        }
        ExprKind::Ternary(a, b, c) => {
            go(a);
            go(b);
            go(c)
        }
        ExprKind::Str(parts) => parts.iter_mut().for_each(|p| {
            if let InterpPart::Expr(x) = p {
                go(x)
            }
        }),
        _ => {}
    }
}
