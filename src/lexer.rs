//! Lexer: source text -> tokens.
//!
//! Strings with `{...}` interpolation keep the raw code inside the braces;
//! the parser re-lexes and parses it as an expression.

use crate::error::{AryanError, Pos};

#[derive(Debug, Clone, PartialEq)]
pub enum StrPart {
    Lit(String),
    Code(String, Pos),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Int(i64),
    Float(f64),
    Str(Vec<StrPart>),
    Ident(String),
    // keywords
    Spell, Summon, Brew, Yeet, Perhaps, Otherwise, Spin, Chant, In, Bail, Skip,
    Yep, Nope, Nothing, Oops, Try, Peek, Critter, And, Or, Not, Elif, Is,
    // punctuation
    LParen, RParen, LBrace, RBrace, LBracket, RBracket, Comma, Colon, ColonEq, Dot, DotDot, DotDotEq,
    Arrow, FatArrow, Pipe, PipeGt, Plus, PlusPlus, Minus, Star, Slash, Percent, Caret,
    Assign, PlusEq, MinusEq, StarEq, SlashEq, PercentEq,
    EqEq, NotEq, Lt, Le, Gt, Ge, Question, QQ, Bang,
    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub tok: Tok,
    pub pos: Pos,
}

fn keyword(s: &str) -> Option<Tok> {
    use Tok::*;
    Some(match s {
        "spell" => Spell, "summon" => Summon, "brew" => Brew, "yeet" => Yeet,
        "perhaps" => Perhaps, "otherwise" => Otherwise, "spin" => Spin, "chant" => Chant,
        "in" => In, "bail" => Bail, "skip" => Skip, "yep" => Yep, "nope" => Nope,
        "nothing" => Nothing, "oops" => Oops, "try" => Try, "peek" => Peek,
        "critter" => Critter, "and" => And, "or" => Or, "not" => Not,
        // plain-English spellings of the same keywords, so beginners can write what they expect
        "if" => Perhaps, "else" => Otherwise, "elif" => Elif, "while" => Spin, "for" => Chant,
        "return" => Yeet, "break" => Bail, "continue" => Skip, "true" => Yep, "false" => Nope,
        "fn" => Spell, "is" => Is,
        _ => return None,
    })
}

impl Tok {
    pub fn symbol(&self) -> &'static str {
        use Tok::*;
        match self {
            Spell => "spell", Summon => "summon", Brew => "brew", Yeet => "yeet",
            Perhaps => "perhaps", Otherwise => "otherwise", Spin => "spin", Chant => "chant",
            In => "in", Bail => "bail", Skip => "skip", Yep => "yep", Nope => "nope",
            Nothing => "nothing", Oops => "oops", Try => "try", Peek => "peek",
            Critter => "critter", And => "and", Or => "or", Not => "not", Elif => "elif", Is => "is",
            LParen => "(", RParen => ")", LBrace => "{", RBrace => "}", LBracket => "[",
            RBracket => "]", Comma => ",", Colon => ":", ColonEq => ":=", Pipe => "|", PipeGt => "|>",
            PlusPlus => "++", Caret => "^", Dot => ".", DotDot => "..", DotDotEq => "..=", Arrow => "->",
            FatArrow => "=>", Plus => "+", Minus => "-", Star => "*", Slash => "/",
            Percent => "%", Assign => "=", PlusEq => "+=", MinusEq => "-=", StarEq => "*=",
            SlashEq => "/=", PercentEq => "%=", EqEq => "==", NotEq => "!=", Lt => "<",
            Le => "<=", Gt => ">", Ge => ">=", Question => "?", QQ => "??", Bang => "!",
            Int(_) | Float(_) | Str(_) | Ident(_) | Eof => "",
        }
    }

    pub fn is_keyword(&self) -> bool {
        self.symbol().chars().next().is_some_and(|c| c.is_ascii_alphabetic())
    }

    pub fn describe(&self) -> String {
        match self {
            Tok::Int(n) => format!("number `{n}`"),
            Tok::Float(f) => format!("number `{f}`"),
            Tok::Str(_) => "a string".into(),
            Tok::Ident(s) => format!("`{s}`"),
            Tok::Eof => "the end of the file".into(),
            other => format!("`{}`", other.symbol()),
        }
    }
}

struct Lexer {
    c: Vec<char>,
    i: usize,
    line: usize,
    col: usize,
}

impl Lexer {
    fn peek(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }
    fn peek2(&self) -> Option<char> {
        self.c.get(self.i + 1).copied()
    }
    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.i += 1;
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }
    fn pos(&self) -> Pos {
        Pos { line: self.line, col: self.col }
    }

    fn digits(&mut self, s: &mut String) {
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                s.push(c);
            } else if c != '_' {
                break;
            }
            self.bump();
        }
    }

    fn number(&mut self, pos: Pos) -> Result<Tok, AryanError> {
        let mut s = String::new();
        self.digits(&mut s);
        if self.peek() == Some('.') && self.peek2().is_some_and(|c| c.is_ascii_digit()) {
            s.push('.');
            self.bump();
            self.digits(&mut s);
            return s
                .parse::<f64>()
                .map(Tok::Float)
                .map_err(|_| AryanError::new("this number makes no sense", pos));
        }
        s.parse::<i64>()
            .map(Tok::Int)
            .map_err(|_| AryanError::new("this number is too big for an `int` (64 bits)", pos))
    }

    fn string(&mut self, start: Pos) -> Result<Tok, AryanError> {
        self.bump(); // opening quote
        let mut parts = Vec::new();
        let mut lit = String::new();
        let unclosed = || {
            AryanError::new("this string never ends", start)
                .hint("strings live on one line - add a closing `\"` (use `\\n` for newlines)")
        };
        loop {
            match self.bump() {
                None | Some('\n') => return Err(unclosed()),
                Some('"') => break,
                Some('\\') => {
                    let esc_pos = self.pos();
                    let c = match self.bump() {
                        Some('n') => '\n',
                        Some('t') => '\t',
                        Some('r') => '\r',
                        Some('0') => '\0',
                        Some('\\') => '\\',
                        Some('"') => '"',
                        Some('{') => '{',
                        Some('}') => '}',
                        _ => {
                            return Err(AryanError::new("unknown escape in string", esc_pos)
                                .hint("known escapes: \\n \\t \\r \\0 \\\\ \\\" \\{ \\}"))
                        }
                    };
                    lit.push(c);
                }
                Some('{') => {
                    if !lit.is_empty() {
                        parts.push(StrPart::Lit(std::mem::take(&mut lit)));
                    }
                    let code_pos = self.pos();
                    let mut depth = 1;
                    let mut code = String::new();
                    loop {
                        match self.bump() {
                            None | Some('\n') => {
                                return Err(AryanError::new("this `{` in a string never closes", code_pos)
                                    .hint("write `\\{` for a literal brace"))
                            }
                            Some('{') => {
                                depth += 1;
                                code.push('{');
                            }
                            Some('}') => {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                                code.push('}');
                            }
                            Some(c) => code.push(c),
                        }
                    }
                    if code.trim().is_empty() {
                        return Err(AryanError::new("empty `{}` in a string", code_pos)
                            .hint("put a value inside, like \"{name}\", or write `\\{\\}` for literal braces"));
                    }
                    parts.push(StrPart::Code(code, code_pos));
                }
                Some(c) => lit.push(c),
            }
        }
        if !lit.is_empty() {
            parts.push(StrPart::Lit(lit));
        }
        Ok(Tok::Str(parts))
    }

    fn punct(&mut self, pos: Pos) -> Result<Tok, AryanError> {
        use Tok::*;
        let c = self.bump().unwrap();
        let next = self.peek();
        let mut two = |t: Tok| {
            self.bump();
            t
        };
        Ok(match (c, next) {
            ('(', _) => LParen,
            (')', _) => RParen,
            ('{', _) => LBrace,
            ('}', _) => RBrace,
            ('[', _) => LBracket,
            (']', _) => RBracket,
            (',', _) => Comma,
            (':', Some('=')) => two(ColonEq),
            (':', _) => Colon,
            ('|', Some('>')) => two(PipeGt),
            ('|', _) => Pipe,
            ('^', _) => Caret,
            ('.', Some('.')) => {
                self.bump();
                if self.peek() == Some('=') {
                    self.bump();
                    DotDotEq
                } else {
                    DotDot
                }
            }
            ('.', _) => Dot,
            ('-', Some('>')) => two(Arrow),
            ('-', Some('=')) => two(MinusEq),
            ('-', _) => Minus,
            ('=', Some('>')) => two(FatArrow),
            ('=', Some('=')) => two(EqEq),
            ('=', _) => Assign,
            ('+', Some('=')) => two(PlusEq),
            ('+', Some('+')) => two(PlusPlus),
            ('+', _) => Plus,
            ('*', Some('=')) => two(StarEq),
            ('*', _) => Star,
            ('/', Some('=')) => two(SlashEq),
            ('/', _) => Slash,
            ('%', Some('=')) => two(PercentEq),
            ('%', _) => Percent,
            ('!', Some('=')) => two(NotEq),
            ('!', _) => Bang,
            ('<', Some('=')) => two(Le),
            ('<', _) => Lt,
            ('>', Some('=')) => two(Ge),
            ('>', _) => Gt,
            ('?', Some('?')) => two(QQ),
            ('?', _) => Question,
            _ => {
                let mut e = AryanError::new(format!("aryan doesn't know the symbol `{c}`"), pos);
                if c == ';' {
                    e = e.hint("aryan doesn't need semicolons - just start a new line");
                } else if c == '&' {
                    e = e.hint("aryan writes `and` / `or`");
                }
                return Err(e);
            }
        })
    }
}

pub fn lex(src: &str, start: Pos) -> Result<Vec<Token>, AryanError> {
    let mut lx = Lexer { c: src.chars().collect(), i: 0, line: start.line, col: start.col };
    let mut out = Vec::new();
    while let Some(ch) = lx.peek() {
        if ch.is_whitespace() {
            lx.bump();
            continue;
        }
        if ch == '#' {
            while lx.peek().is_some_and(|c| c != '\n') {
                lx.bump();
            }
            continue;
        }
        let pos = lx.pos();
        let tok = if ch.is_ascii_digit() {
            lx.number(pos)?
        } else if ch.is_ascii_alphabetic() || ch == '_' {
            let mut s = String::new();
            while let Some(c) = lx.peek() {
                if c.is_ascii_alphanumeric() || c == '_' {
                    s.push(c);
                    lx.bump();
                } else {
                    break;
                }
            }
            keyword(&s).unwrap_or(Tok::Ident(s))
        } else if ch == '"' {
            lx.string(pos)?
        } else {
            lx.punct(pos)?
        };
        out.push(Token { tok, pos });
    }
    out.push(Token { tok: Tok::Eof, pos: lx.pos() });
    Ok(out)
}
