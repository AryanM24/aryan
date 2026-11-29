//! Error type + pretty rendering with source snippets.

use std::io::IsTerminal;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

#[derive(Debug, Clone)]
pub struct AryanError {
    pub msg: String,
    pub pos: Pos,
    pub hint: Option<String>,
}

impl AryanError {
    pub fn new(msg: impl Into<String>, pos: Pos) -> Self {
        AryanError { msg: msg.into(), pos, hint: None }
    }

    pub fn hint(mut self, h: impl Into<String>) -> Self {
        self.hint = Some(h.into());
        self
    }

    pub fn render(&self, file: &str, src: &str) -> String {
        let color = std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none();
        let (red, blue, yellow, bold, reset) = if color {
            ("\x1b[31;1m", "\x1b[34;1m", "\x1b[33;1m", "\x1b[1m", "\x1b[0m")
        } else {
            ("", "", "", "", "")
        };
        let line_no = self.pos.line.max(1);
        let line_src = src.lines().nth(line_no - 1).unwrap_or("");
        let num = line_no.to_string();
        let pad = " ".repeat(num.len());
        let caret_pad: String = line_src
            .chars()
            .take(self.pos.col.saturating_sub(1))
            .map(|c| if c == '\t' { '\t' } else { ' ' })
            .collect();

        let mut s = format!("{red}💀 skill issue:{reset} {bold}{}{reset}\n", self.msg);
        s += &format!("{pad}{blue}-->{reset} {file}:{}:{}\n", line_no, self.pos.col);
        s += &format!("{pad} {blue}|{reset}\n");
        s += &format!("{blue}{num} |{reset} {line_src}\n");
        s += &format!("{pad} {blue}|{reset} {caret_pad}{red}^{reset}\n");
        if let Some(h) = &self.hint {
            let h = h.replace('\n', &format!("\n{pad}         "));
            s += &format!("{pad} {blue}={reset} {yellow}hint:{reset} {h}\n");
        }
        s
    }
}

/// Words from other languages that people type out of habit.
/// Returns a friendly hint pointing at the aryan way.
pub fn habit(word: &str) -> Option<&'static str> {
    Some(match word {
        "let" | "var" | "const" => "aryan writes `x := 5` or `summon x = 5` (or `brew x = 5` if it changes)",
        "mut" => "aryan writes `brew x = ...` for values that change",
        "fn" | "func" | "def" | "function" => "aryan writes `spell name(a: int) -> int { ... }`",
        "return" => "aryan `yeet`s values: `yeet x` (or just end the spell with the value)",
        "if" => "aryan writes `perhaps cond { ... }`",
        "else" | "elif" => "aryan writes `otherwise { ... }` / `otherwise perhaps cond { ... }`",
        "while" | "loop" => "aryan writes `spin cond { ... }`",
        "for" => "aryan writes `chant i in 0..10 { ... }`",
        "break" => "aryan `bail`s out of loops",
        "continue" => "aryan `skip`s to the next loop round",
        "struct" | "class" => "aryan writes `critter Name { field: type }`",
        "match" | "switch" => "not in aryan v1 yet - use `perhaps` / `otherwise perhaps`",
        "raise" | "throw" => "aryan writes `oops \"message\"` (only inside spells returning `!T`)",
        "true" => "aryan says `yep`",
        "false" => "aryan says `nope`",
        "null" | "nil" | "None" | "undefined" => "aryan says `nothing` (and only `?T` types can be `nothing`)",
        "print" | "println" | "printf" | "puts" => "aryan `shout`s: `shout(...)` (newline) or `whisper(...)` (no newline)",
        "panic" => "aryan says `oops \"message\"` from a spell returning `!T`",
        "lambda" => "aryan lambdas look like `|x| x * 2` - or just `_ * 2` inside a call",
        "self" | "this" => "aryan has no methods, but `x.spell(y)` calls `spell(x, y)`",
        _ => return None,
    })
}

/// Habit words that only make sense as statements - the parser rejects these early.
pub fn is_statement_habit(word: &str) -> bool {
    matches!(
        word,
        "let" | "var" | "const" | "mut" | "fn" | "func" | "def" | "function" | "return" | "if"
            | "else" | "elif" | "while" | "loop" | "for" | "break" | "continue" | "struct"
            | "class" | "match" | "switch" | "raise" | "throw"
    )
}

/// Closest candidate within a small edit distance (for "did you mean" hints).
pub fn did_you_mean<'a>(name: &str, candidates: impl Iterator<Item = &'a str>) -> Option<String> {
    let max = if name.len() <= 3 { 1 } else { 2 };
    candidates
        .filter(|c| *c != name)
        .map(|c| (levenshtein(name, c), c))
        .filter(|(d, _)| *d <= max)
        .min_by_key(|(d, _)| *d)
        .map(|(_, c)| format!("did you mean `{c}`?"))
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        prev = cur;
    }
    prev[b.len()]
}
