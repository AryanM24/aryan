//! The standard library. Every builtin is type-checked here and expanded inline into C
//! (usually a loop inside a statement expression), so the C compiler can optimize it all.

use super::repr::Mode;
use super::*;

pub(crate) const BUILTINS: &[&str] = &[
    // output & conversion
    "shout", "say", "print", "whisper", "ask", "str", "to_json", "parse_int", "parse_float", "to_float", "to_int", "is_number", "type_of",
    "its_giving",
    // math
    "abs", "sqrt", "floor", "ceil", "round", "log", "log10", "exp", "sin", "cos", "tan", "even", "odd", "pow", "min",
    "max", "clamp", "gcd", "lcm", "pi", "random", "random_int", "seed",
    // text
    "len", "upper", "lower", "trim", "split", "words", "lines", "chars", "join", "contains", "starts_with",
    "ends_with", "replace", "find", "repeat", "reverse", "pad_left", "pad_right", "ord", "chr", "fixed",
    // lists
    "push", "pop", "clear", "get", "first", "last", "map", "filter", "select", "reject", "reduce", "fold", "scan",
    "each", "any", "all", "count", "sort", "sort_desc", "sort_by", "sort_by_desc", "unique", "take", "drop",
    "flatten", "chunk", "zip_with", "index_of", "range", "fill", "linspace", "nest", "nest_list", "tally",
    "group_by",
    // stats
    "sum", "product", "mean", "median", "stddev", "variance", "percentile", "argmin", "argmax", "cumsum", "diff",
    "normalize", "dot",
    // maps
    "keys", "values", "has", "remove",
    // data & io
    "read_file", "write_file", "append_file", "read_lines", "read_csv", "parse_csv", "to_csv", "table", "bars",
    "exists", "input", "args", "env", "exit", "now", "clock", "sleep",
    // the important ones
    "Tatted", "fr", "no_cap", "skill_issue", "bruh", "mid", "sigma", "goat", "flop", "highkey", "lowkey", "based",
    "unbased", "sus", "cook", "vibe_check", "mog", "yap", "aura", "bet", "ratio", "touch_grass",
];

/// One-argument builtins that automatically map over lists (Wolfram's "Listable").
const LISTABLE: &[&str] = &[
    "abs", "sqrt", "floor", "ceil", "round", "log", "log10", "exp", "sin", "cos", "tan", "even", "odd", "upper",
    "lower", "highkey", "lowkey", "trim", "to_float", "to_int", "chr", "ord", "based", "parse_int",
    "parse_float", "is_number", "Tatted",
];

impl Compiler {
    fn arg(&mut self, e: &Expr) -> R<(String, Ty)> {
        let (c, t) = self.expr(e, None)?;
        if t == Ty::Void {
            return Err(ge("this doesn't produce a value", e.pos));
        }
        Ok((c, t))
    }

    fn list_arg(&mut self, e: &Expr, fname: &str) -> R<(String, Ty)> {
        let (c, t) = self.arg(e)?;
        match t {
            Ty::List(et) => Ok((c, *et)),
            Ty::Map(..) if matches!(fname, "map" | "filter" | "each" | "sum") => Err(ge(
                format!("`{fname}` works on lists - for a map use `{fname}(values(m), ...)` or `{fname}(keys(m), ...)`"),
                e.pos,
            )),
            t => Err(ge(format!("`{fname}` needs a list, but this is `{}`", t.name()), e.pos)),
        }
    }

    fn num_kind(&self, t: &Ty, fname: &str, pos: Pos) -> R<u8> {
        match t {
            Ty::Int => Ok(0),
            Ty::Float => Ok(1),
            _ => Err(ge(format!("`{fname}` needs numbers (`[int]` or `[float]`), not `[{}]`", t.name()), pos)),
        }
    }

    fn scalar_kind(&self, t: &Ty, fname: &str, pos: Pos) -> R<u8> {
        t.kind().ok_or_else(|| {
            ge(format!("`{fname}` works on lists of int, float, bool or str - not `[{}]`", t.name()), pos)
                .hint("for lists of critters, use a key: `sort_by(xs, _.field)`")
        })
    }

    fn float_arg(&mut self, e: &Expr) -> R<String> {
        let (c, t) = self.arg(e)?;
        match t {
            Ty::Float => Ok(c),
            Ty::Int => Ok(format!("((double)({c}))")),
            t => Err(ge(format!("expected a number, but this is `{}`", t.name()), e.pos)),
        }
    }

    /// Evaluate `code` once into a temporary, then compile `f` with a name referring to it.
    fn via_tmp(&mut self, code: String, t: &Ty, pos: Pos, f: impl FnOnce(&mut Self, &Expr) -> R<(String, Ty)>) -> R<(String, Ty)> {
        self.push_scope();
        let name = format!("__b{}", self.counter + 1);
        let cn = self.declare(&name, t.clone(), false);
        let ct = self.cty(t)?;
        let r = f(self, &Expr { kind: ExprKind::Var(name), pos });
        self.pop_scope();
        let (c, rt) = r?;
        Ok((format!("({{ {ct} {cn} = {code}; {c}; }})"), rt))
    }

    /// Loop skeleton over list `src` with element type `et`: returns (prefix, elem var, suffix pieces).
    fn loop_parts(&mut self, src: &str, et: &Ty) -> R<(String, String, String, String)> {
        let (s, i, x) = (self.tmp(), self.tmp(), self.tmp());
        let ec = self.cty(et)?;
        let head = format!("ar_list {s} = {src}; for (int64_t {i} = 0; {i} < {s}.len; {i}++) {{ {ec} {x} = AR_LDATA({s}, {ec})[{i}];");
        Ok((head, x, s, i))
    }

    fn opt_of(&mut self, t: &Ty, has: &str, val: &str) -> R<String> {
        let oc = self.cty(&Ty::opt(t.clone()))?;
        Ok(format!("({has} ? ({oc}){{.has = true, .val = {val}}} : ({oc}){{.has = false}})"))
    }

    /// Turn rows of anything into `[[str]]` for table/to_csv. Returns code of type [[str]].
    fn rows_as_text(&mut self, c: String, t: &Ty, fname: &str, pos: Pos) -> R<String> {
        let rows = self.tmp();
        Ok(match t {
            Ty::List(row) => match &**row {
                Ty::List(cell) if **cell == Ty::Str => c,
                Ty::List(cell) => {
                    let (x, y) = (self.tmp(), self.tmp());
                    let d = self.display(y.clone(), cell, pos)?;
                    let inner = self.map_list(&x, cell, &Ty::Str, &y, &d)?;
                    self.map_list(&c, row, &Ty::list(Ty::Str), &x, &inner)?
                }
                Ty::Struct(n) => {
                    let fields = self.structs[n].fields.clone();
                    let x = self.tmp();
                    let mut cells = vec![];
                    for (f, ft) in &fields {
                        cells.push(self.display(format!("{x}.f_{f}"), ft, pos)?);
                    }
                    let row_code = self.str_list_code(&cells);
                    let header: Vec<String> = fields.iter().map(|(f, _)| c_lit(f)).collect();
                    let header = self.str_list_code(&header);
                    let body = self.map_list(&c, row, &Ty::list(Ty::Str), &x, &row_code)?;
                    let h = self.tmp();
                    format!("({{ ar_list {h} = {header}; ar_list {rows} = ar_list_alloc(1, sizeof(ar_list)); AR_LDATA({rows}, ar_list)[0] = {h}; {rows}.len = 1; ar_list_concat({rows}, {body}, sizeof(ar_list), NULL); }})")
                }
                cell => {
                    let x = self.tmp();
                    let d = self.display(x.clone(), cell, pos)?;
                    let one = self.str_list_code(&[d]);
                    self.map_list(&c, cell, &Ty::list(Ty::Str), &x, &one)?
                }
            },
            Ty::Map(k, v) => {
                let (kc, vc) = (self.cty(k)?, self.cty(v)?);
                let (m, e) = (self.tmp(), self.tmp());
                let kd = self.display(format!("(({kc} *)(void *){m}.b->keys)[{e}]"), k, pos)?;
                let vd = self.display(format!("*({vc} *)(void *)({m}.b->vals + {e} * sizeof({vc}))"), v, pos)?;
                let header = self.str_list_code(&[c_lit("key"), c_lit("value")]);
                let row = self.str_list_code(&[kd, vd]);
                format!("({{ ar_map {m} = {c}; ar_list {rows} = {{0}}; ar_list _h = {header}; ar_list_push(&{rows}, &_h, sizeof(ar_list), NULL); for (int64_t {e} = 0; {m}.b && {e} < {m}.b->n; {e}++) {{ if (!{m}.b->alive[{e}]) continue; ar_list _r = {row}; ar_list_push(&{rows}, &_r, sizeof(ar_list), NULL); }} {rows}; }})")
            }
            t => return Err(ge(format!("`{fname}` needs rows (a list of lists, a list of critters, or a map), not `{}`", t.name()), pos)),
        })
    }

    fn str_list_code(&mut self, items: &[String]) -> String {
        let l = self.tmp();
        let mut s = format!("({{ ar_list {l} = ar_list_alloc({}, sizeof(ar_str));", items.len().max(1));
        for (i, it) in items.iter().enumerate() {
            s += &format!(" AR_LDATA({l}, ar_str)[{i}] = {it};");
        }
        s += &format!(" {l}.len = {}; {l}; }})", items.len());
        s
    }

    pub(crate) fn builtin(&mut self, name: &str, args: &[Expr], pos: Pos, _want: Option<&Ty>) -> R<Option<(String, Ty)>> {
        if !BUILTINS.contains(&name) {
            return Ok(None);
        }
        let n = args.len();
        let line = pos.line;
        let arity = |ok: bool, desc: &str| -> R<()> {
            if ok {
                Ok(())
            } else {
                Err(ge(format!("`{name}` takes {desc}, but got {n}"), pos))
            }
        };

        // Listable: `sqrt(xs)` == `xs.map(sqrt)`
        if LISTABLE.contains(&name) && n == 1 {
            let (c, t) = self.arg(&args[0])?;
            if let Ty::List(et) = &t {
                let et = (**et).clone();
                self.push_scope();
                let vname = format!("__l{}", self.counter + 1);
                let x = self.declare(&vname, et.clone(), false);
                let r = self.builtin(name, &[Expr { kind: ExprKind::Var(vname), pos: args[0].pos }], pos, None);
                self.pop_scope();
                let (bc, bt) = r?.unwrap();
                return Ok(Some((self.map_list(&c, &et, &bt, &x, &bc)?, Ty::list(bt))));
            }
            if !matches!(&args[0].kind, ExprKind::Var(v) if v.starts_with("__")) {
                return Ok(Some(self.via_tmp(c, &t, pos, |this, v| Ok(this.builtin(name, &[v.clone()], pos, None)?.unwrap()))?));
            }
        }

        let r: (String, Ty) = match name {
            // ---------- output & conversion ----------
            // `say "total:", n` prints the values separated by spaces
            "shout" | "say" | "print" | "whisper" => {
                let mut parts = vec![];
                for a in args {
                    let (c, t) = self.arg(a)?;
                    parts.push(self.display(c, &t, a.pos)?);
                }
                let s = match parts.len() {
                    0 => c_lit(""),
                    1 => parts.pop().unwrap(),
                    _ => {
                        let b = self.tmp();
                        let adds: Vec<String> = parts.iter().map(|p| format!("ar_sb_add(&{b}, {p});")).collect();
                        format!("({{ ar_sb {b} = {{0}}; {} ar_sb_done(&{b}); }})", adds.join(" ar_sb_byte(&{b}, ' '); ").replace("{b}", &b))
                    }
                };
                (format!("ar_print({s}, {})", name != "whisper"), Ty::Void)
            }
            // `name = ask "What's your name? "` (empty text at the end of input)
            "ask" => {
                arity(n <= 1, "0 or 1 ingredients (a question)")?;
                let q = if n == 1 {
                    let (c, t) = self.arg(&args[0])?;
                    self.display(c, &t, args[0].pos)?
                } else {
                    c_lit("")
                };
                ("({ ar_print(Q, false); opt_str _a = ar_input(); _a.has ? _a.val : AR_LIT(\"\"); })".replace("Q", &q), Ty::Str)
            }
            "str" => {
                arity(n == 1, "1 ingredient")?;
                let (c, t) = self.arg(&args[0])?;
                (self.display(c, &t, args[0].pos)?, Ty::Str)
            }
            "to_json" => {
                arity(n == 1, "1 ingredient")?;
                let (c, t) = self.arg(&args[0])?;
                (self.json(c, &t, args[0].pos)?, Ty::Str)
            }
            "type_of" | "its_giving" => {
                arity(n == 1, "1 ingredient")?;
                let (c, t) = self.expr(&args[0], None)?;
                let label = t.name();
                (format!("({{ (void)({c}); {}; }})", c_lit(&label)), Ty::Str)
            }
            "parse_int" => {
                arity(n == 1, "1 ingredient")?;
                (format!("ar_parse_int({})", self.expr_as(&args[0], &Ty::Str)?), Ty::res(Ty::Int))
            }
            "parse_float" => {
                arity(n == 1, "1 ingredient")?;
                (format!("ar_parse_float({})", self.expr_as(&args[0], &Ty::Str)?), Ty::res(Ty::Float))
            }
            "is_number" => {
                arity(n == 1, "1 ingredient")?;
                (format!("ar_is_number({})", self.expr_as(&args[0], &Ty::Str)?), Ty::Bool)
            }
            "to_float" => {
                arity(n == 1, "1 ingredient")?;
                (self.float_arg(&args[0])?, Ty::Float)
            }
            "to_int" => {
                arity(n == 1, "1 ingredient")?;
                let (c, t) = self.arg(&args[0])?;
                match t {
                    Ty::Int => (c, Ty::Int),
                    Ty::Float => (format!("ar_f2i({c}, {line})"), Ty::Int),
                    Ty::Bool => (format!("((int64_t)({c}))"), Ty::Int),
                    t => return Err(ge(format!("`to_int` needs a float, but this is `{}`", t.name()), args[0].pos)
                        .hint("to read a number out of text, use `parse_int(s)`")),
                }
            }

            // ---------- math ----------
            "abs" => {
                arity(n == 1, "1 ingredient")?;
                let (c, t) = self.arg(&args[0])?;
                match t {
                    Ty::Int => (format!("({{ int64_t _a = {c}; _a < 0 ? -_a : _a; }})"), Ty::Int),
                    Ty::Float => (format!("fabs({c})"), Ty::Float),
                    t => return Err(ge(format!("`abs` needs a number, not `{}`", t.name()), args[0].pos)),
                }
            }
            "sqrt" | "log" | "log10" | "exp" | "sin" | "cos" | "tan" => {
                arity(n == 1, "1 ingredient")?;
                let c = self.float_arg(&args[0])?;
                (format!("{name}({c})"), Ty::Float)
            }
            "floor" | "ceil" | "round" => {
                arity(n == 1, "1 ingredient")?;
                let (c, t) = self.arg(&args[0])?;
                match t {
                    Ty::Int => (c, Ty::Int),
                    Ty::Float => (format!("ar_f2i({name}({c}), {line})"), Ty::Int),
                    t => return Err(ge(format!("`{name}` needs a number, not `{}`", t.name()), args[0].pos)),
                }
            }
            "even" | "odd" => {
                arity(n == 1, "1 ingredient")?;
                let c = self.expr_as(&args[0], &Ty::Int)?;
                (format!("(({c}) % 2 {} 0)", if name == "even" { "==" } else { "!=" }), Ty::Bool)
            }
            "pow" => {
                arity(n == 2, "2 ingredients")?;
                let (a, at) = self.arg(&args[0])?;
                let (b, bt) = self.arg(&args[1])?;
                self.binary_codes(BinOp::Pow, &a, &at, &b, &bt, pos)?
            }
            "min" | "max" | "goat" | "flop" if n == 2 => {
                let (a, at) = self.arg(&args[0])?;
                let b = self.expr_as(&args[1], &at)?;
                let want_max = matches!(name, "max" | "goat");
                let (x, y) = (self.tmp(), self.tmp());
                let ac = self.cty(&at)?;
                let cmp = match at {
                    Ty::Int | Ty::Float => format!("{x} {} {y}", if want_max { ">=" } else { "<=" }),
                    Ty::Str => format!("ar_str_cmp({x}, {y}) {} 0", if want_max { ">=" } else { "<=" }),
                    _ => return Err(ge(format!("`{name}` compares numbers or strings, not `{}`", at.name()), pos)),
                };
                (format!("({{ {ac} {x} = {a}; {ac} {y} = {b}; ({cmp}) ? {x} : {y}; }})"), at)
            }
            "min" | "max" | "goat" | "flop" | "argmin" | "argmax" => {
                arity(n == 1, "1 ingredient (a list), or 2 values")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let k = self.scalar_kind(&et, name, pos)?;
                let want_max = matches!(name, "max" | "goat" | "argmax");
                let (l, i) = (self.tmp(), self.tmp());
                let ec = self.cty(&et)?;
                if name.starts_with("arg") {
                    let o = self.opt_of(&Ty::Int, &format!("{i} >= 0"), &i)?;
                    (format!("({{ ar_list {l} = {c}; int64_t {i} = ar_argext({l}, {k}, {want_max}); {o}; }})"), Ty::opt(Ty::Int))
                } else {
                    let o = self.opt_of(&et, &format!("{i} >= 0"), &format!("AR_LDATA({l}, {ec})[{i}]"))?;
                    (format!("({{ ar_list {l} = {c}; int64_t {i} = ar_argext({l}, {k}, {want_max}); {o}; }})"), Ty::opt(et))
                }
            }
            "clamp" => {
                arity(n == 3, "3 ingredients (x, lo, hi)")?;
                let (x, t) = self.arg(&args[0])?;
                if !t.is_num() {
                    return Err(ge(format!("`clamp` needs a number, not `{}`", t.name()), args[0].pos));
                }
                let lo = self.expr_as(&args[1], &t)?;
                let hi = self.expr_as(&args[2], &t)?;
                let tc = self.cty(&t)?;
                (format!("({{ {tc} _x = {x}, _lo = {lo}, _hi = {hi}; _x < _lo ? _lo : _x > _hi ? _hi : _x; }})"), t)
            }
            "gcd" | "lcm" => {
                arity(n == 2, "2 ingredients")?;
                let a = self.expr_as(&args[0], &Ty::Int)?;
                let b = self.expr_as(&args[1], &Ty::Int)?;
                if name == "gcd" {
                    (format!("ar_gcd({a}, {b})"), Ty::Int)
                } else {
                    (format!("({{ int64_t _a = {a}, _b = {b}, _g = ar_gcd(_a, _b); _g ? (_a / _g * _b < 0 ? -(_a / _g * _b) : _a / _g * _b) : 0; }})"), Ty::Int)
                }
            }
            "pi" => {
                arity(n == 0, "no ingredients")?;
                ("3.14159265358979323846".into(), Ty::Float)
            }
            "random" => {
                arity(n == 0, "no ingredients")?;
                ("ar_random()".into(), Ty::Float)
            }
            "random_int" => {
                arity(n == 2, "2 ingredients (lo, hi)")?;
                let a = self.expr_as(&args[0], &Ty::Int)?;
                let b = self.expr_as(&args[1], &Ty::Int)?;
                (format!("ar_random_int({a}, {b}, {line})"), Ty::Int)
            }
            "seed" => {
                arity(n == 1, "1 ingredient")?;
                (format!("ar_seed({})", self.expr_as(&args[0], &Ty::Int)?), Ty::Void)
            }

            // ---------- text ----------
            "len" => {
                arity(n == 1, "1 ingredient")?;
                let (c, t) = self.arg(&args[0])?;
                match t {
                    Ty::Str => (format!("ar_str_len({c})"), Ty::Int),
                    Ty::List(_) => (format!("(({c}).len)"), Ty::Int),
                    Ty::Map(..) => (format!("ar_map_len({c})"), Ty::Int),
                    t => return Err(ge(format!("`len` works on strings, lists and maps, not `{}`", t.name()), args[0].pos)),
                }
            }
            "upper" | "highkey" | "lower" | "lowkey" | "trim" | "based" => {
                arity(n == 1, "1 ingredient")?;
                let c = self.expr_as(&args[0], &Ty::Str)?;
                let f = match name {
                    "upper" | "highkey" => "ar_upper",
                    "lower" | "lowkey" => "ar_lower",
                    "trim" => "ar_trim",
                    _ => "ar_base64",
                };
                (format!("{f}({c})"), Ty::Str)
            }
            "unbased" => {
                arity(n == 1, "1 ingredient")?;
                (format!("ar_unbase64({})", self.expr_as(&args[0], &Ty::Str)?), Ty::res(Ty::Str))
            }
            "split" => {
                arity(n == 1 || n == 2, "1 or 2 ingredients")?;
                let s = self.expr_as(&args[0], &Ty::Str)?;
                if n == 1 {
                    (format!("ar_words({s})"), Ty::list(Ty::Str))
                } else {
                    (format!("ar_split({s}, {})", self.expr_as(&args[1], &Ty::Str)?), Ty::list(Ty::Str))
                }
            }
            "words" | "lines" | "chars" => {
                arity(n == 1, "1 ingredient")?;
                (format!("ar_{name}({})", self.expr_as(&args[0], &Ty::Str)?), Ty::list(Ty::Str))
            }
            "join" => {
                arity(n == 1 || n == 2, "1 or 2 ingredients")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let c = if et == Ty::Str {
                    c
                } else {
                    let x = self.tmp();
                    let d = self.display(x.clone(), &et, pos)?;
                    self.map_list(&c, &et, &Ty::Str, &x, &d)?
                };
                let sep = if n == 2 { self.expr_as(&args[1], &Ty::Str)? } else { c_lit("") };
                (format!("ar_join({c}, {sep})"), Ty::Str)
            }
            "contains" | "has" => {
                arity(n == 2, "2 ingredients")?;
                let (hc, ht) = self.arg(&args[0])?;
                let want = match &ht {
                    Ty::List(e) => Some((**e).clone()),
                    Ty::Map(k, _) => Some((**k).clone()),
                    _ => Some(Ty::Str),
                };
                let (nc, nt) = self.expr(&args[1], want.as_ref())?;
                let nc = self.coerce(nc, &nt, want.as_ref().unwrap(), args[1].pos)?;
                return Ok(Some(self_membership(self, nc, want.as_ref().unwrap(), hc, &ht, pos)?));
            }
            "starts_with" | "ends_with" => {
                arity(n == 2, "2 ingredients")?;
                let a = self.expr_as(&args[0], &Ty::Str)?;
                let b = self.expr_as(&args[1], &Ty::Str)?;
                (format!("ar_{name}({a}, {b})"), Ty::Bool)
            }
            "replace" => {
                arity(n == 3, "3 ingredients (text, from, to)")?;
                let a = self.expr_as(&args[0], &Ty::Str)?;
                let b = self.expr_as(&args[1], &Ty::Str)?;
                let c = self.expr_as(&args[2], &Ty::Str)?;
                (format!("ar_replace({a}, {b}, {c})"), Ty::Str)
            }
            "repeat" => {
                arity(n == 2, "2 ingredients")?;
                let a = self.expr_as(&args[0], &Ty::Str)?;
                let b = self.expr_as(&args[1], &Ty::Int)?;
                (format!("ar_repeat({a}, {b})"), Ty::Str)
            }
            "reverse" => {
                arity(n == 1, "1 ingredient")?;
                let (c, t) = self.arg(&args[0])?;
                match &t {
                    Ty::Str => (format!("ar_str_reverse({c})"), Ty::Str),
                    Ty::List(e) => {
                        let (ec, er) = (self.cty(e)?, self.eret(e)?);
                        (format!("ar_list_reversed({c}, sizeof({ec}), {er})"), t.clone())
                    }
                    t => return Err(ge(format!("`reverse` works on strings and lists, not `{}`", t.name()), args[0].pos)),
                }
            }
            "pad_left" | "pad_right" => {
                arity(n == 2 || n == 3, "2 or 3 ingredients (value, width, fill)")?;
                let (c, t) = self.arg(&args[0])?;
                let s = self.display(c, &t, args[0].pos)?;
                let w = self.expr_as(&args[1], &Ty::Int)?;
                let fill = if n == 3 { self.expr_as(&args[2], &Ty::Str)? } else { c_lit(" ") };
                (format!("ar_pad({s}, {w}, {fill}, {})", name == "pad_left"), Ty::Str)
            }
            "ord" => {
                arity(n == 1, "1 ingredient")?;
                (format!("ar_ord({}, {line})", self.expr_as(&args[0], &Ty::Str)?), Ty::Int)
            }
            "chr" => {
                arity(n == 1, "1 ingredient")?;
                (format!("ar_chr({})", self.expr_as(&args[0], &Ty::Int)?), Ty::Str)
            }
            "fixed" => {
                arity(n == 2, "2 ingredients (number, digits)")?;
                let x = self.float_arg(&args[0])?;
                let d = self.expr_as(&args[1], &Ty::Int)?;
                (format!("ar_fixed({x}, {d})"), Ty::Str)
            }

            // ---------- lists ----------
            "push" => {
                arity(n == 2, "2 ingredients (list, value)")?;
                let (lv, t, root, m) = self.lvalue(&args[0])?;
                let Ty::List(et) = &t else {
                    return Err(ge(format!("`push` adds to a list, but this is `{}`", t.name()), args[0].pos));
                };
                if !m {
                    return Err(ge(format!("`{root}` was summoned, so it can't change"), args[0].pos)
                        .hint(format!("make it changeable with `brew {root} = ...`")));
                }
                let et = (**et).clone();
                let v = self.expr_as(&args[1], &et)?;
                let v = self.retain_if_place(v, &et, &args[1])?;
                let (ec, er, tv) = (self.cty(&et)?, self.eret(&et)?, self.tmp());
                (format!("({{ {ec} {tv} = {v}; ar_list_push(&({lv}), &{tv}, sizeof({ec}), {er}); }})"), Ty::Void)
            }
            "pop" => {
                arity(n == 1, "1 ingredient")?;
                let (lv, t, root, m) = self.lvalue(&args[0])?;
                let Ty::List(et) = &t else {
                    return Err(ge(format!("`pop` takes from a list, but this is `{}`", t.name()), args[0].pos));
                };
                if !m {
                    return Err(ge(format!("`{root}` was summoned, so it can't change"), args[0].pos));
                }
                let et = (**et).clone();
                let (ec, er, tv, ok) = (self.cty(&et)?, self.eret(&et)?, self.tmp(), self.tmp());
                let o = self.opt_of(&et, &ok, &tv)?;
                (format!("({{ {ec} {tv}; bool {ok} = ar_list_pop(&({lv}), &{tv}, sizeof({ec}), {er}); {o}; }})"), Ty::opt(et))
            }
            "clear" => {
                arity(n == 1, "1 ingredient")?;
                let (lv, t, root, m) = self.lvalue(&args[0])?;
                if !m {
                    return Err(ge(format!("`{root}` was summoned, so it can't change"), args[0].pos));
                }
                match t {
                    Ty::List(_) => (format!("ar_list_clear(&({lv}))"), Ty::Void),
                    Ty::Map(..) => (format!("(void)({lv} = (ar_map){{0}})"), Ty::Void),
                    t => return Err(ge(format!("`clear` empties lists and maps, not `{}`", t.name()), args[0].pos)),
                }
            }
            "remove" => {
                arity(n == 2, "2 ingredients (map, key)")?;
                let (lv, t, root, m) = self.lvalue(&args[0])?;
                let Ty::Map(k, v) = &t else {
                    return Err(ge(format!("`remove` takes keys out of maps, not `{}`", t.name()), args[0].pos)
                        .hint("for lists, use `filter` or slices like `xs[1..]`"));
                };
                if !m {
                    return Err(ge(format!("`{root}` was summoned, so it can't change"), args[0].pos));
                }
                let (k, v) = ((**k).clone(), (**v).clone());
                let key = self.expr_as(&args[1], &k)?;
                let (kc, md, kt) = (self.cty(&k)?, self.mapdesc(&k, &v)?, self.tmp());
                (format!("({{ {kc} {kt} = {key}; ar_map_remove(&({lv}), &{kt}, {md}); }})"), Ty::Bool)
            }
            "get" => {
                arity(n == 2, "2 ingredients")?;
                let (c, t) = self.arg(&args[0])?;
                match &t {
                    Ty::List(et) => {
                        let et = (**et).clone();
                        let i = self.expr_as(&args[1], &Ty::Int)?;
                        let (l, ix, ec) = (self.tmp(), self.tmp(), self.cty(&et)?);
                        let o = self.opt_of(&et, &format!("({ix} >= 0 && {ix} < {l}.len)"), &format!("AR_LDATA({l}, {ec})[{ix}]"))?;
                        (format!("({{ ar_list {l} = {c}; int64_t {ix} = {i}; if ({ix} < 0) {ix} += {l}.len; {o}; }})"), Ty::opt(et))
                    }
                    Ty::Map(..) => return Ok(Some(self.via_tmp(c, &t, pos, |this, v| this.expr(&Expr { kind: ExprKind::Index(Box::new(v.clone()), Box::new(args[1].clone())), pos }, None))?)),
                    t => return Err(ge(format!("`get` works on lists and maps, not `{}`", t.name()), args[0].pos)),
                }
            }
            "first" | "last" => {
                arity(n == 1, "1 ingredient")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let (l, ec) = (self.tmp(), self.cty(&et)?);
                let idx = if name == "first" { "0".to_string() } else { format!("{l}.len - 1") };
                let o = self.opt_of(&et, &format!("{l}.len > 0"), &format!("AR_LDATA({l}, {ec})[{idx}]"))?;
                (format!("({{ ar_list {l} = {c}; {o}; }})"), Ty::opt(et))
            }
            "map" => {
                arity(n == 2, "2 ingredients (list, spell)")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let (fc, rt) = self.fn_arg(&args[1], &[et.clone()], None)?;
                if rt == Ty::Void {
                    return Err(ge("this spell gives nothing back, so there's nothing to map to", args[1].pos)
                        .hint("to just do something for each item, use `each(xs, ...)`"));
                }
                let (f, x) = (self.tmp(), self.tmp());
                let call = self.call_fn(&f, &[et.clone()], &rt, &[x.clone()])?;
                let body = self.map_list(&c, &et, &rt, &x, &call)?;
                (format!("({{ ar_fn {f} = {fc}; {body}; }})"), Ty::list(rt))
            }
            "filter" | "select" | "reject" => {
                arity(n == 2, "2 ingredients (list, test)")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let (fc, _) = self.fn_arg(&args[1], &[et.clone()], Some(&Ty::Bool))?;
                let f = self.tmp();
                let (head, x, s, _) = self.loop_parts(&c, &et)?;
                let call = self.call_fn(&f, &[et.clone()], &Ty::Bool, &[x.clone()])?;
                let (o, ec, er) = (self.tmp(), self.cty(&et)?, self.eret(&et)?);
                let neg = if name == "reject" { "!" } else { "" };
                (format!("({{ ar_fn {f} = {fc}; ar_list {o}; {head} if ({o}.b == NULL) {o} = ar_list_alloc({s}.len, sizeof({ec})); if ({neg}{call}) AR_LDATA({o}, {ec})[{o}.len++] = {x}; }} if ({o}.b == NULL) {o} = (ar_list){{0}}; ar_retain_each({o}, sizeof({ec}), {er}); {o}; }})").replace(&format!("ar_list {o}; "), &format!("ar_list {o} = {{0}}; ")), Ty::list(et))
            }
            "reduce" | "fold" | "scan" => {
                arity(n == 3, "3 ingredients (list, start, spell)")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let (ic, at) = self.arg(&args[1])?;
                if at == Ty::Nothing {
                    return Err(ge("can't tell the type of this starting value", args[1].pos));
                }
                let ic = self.retain_if_place(ic, &at, &args[1])?;
                let (fc, _) = self.fn_arg(&args[2], &[at.clone(), et.clone()], Some(&at))?;
                let (f, acc) = (self.tmp(), self.tmp());
                let (head, x, s, _) = self.loop_parts(&c, &et)?;
                let call = self.call_fn(&f, &[at.clone(), et.clone()], &at, &[acc.clone(), x])?;
                let ac = self.cty(&at)?;
                if name == "scan" {
                    let (o, er) = (self.tmp(), self.eret(&at)?);
                    (format!("({{ ar_fn {f} = {fc}; {ac} {acc} = {ic}; ar_list {o} = {{0}}; {head} {acc} = {call}; ar_list_push(&{o}, &{acc}, sizeof({ac}), {er}); }} (void){s}; {o}; }})"), Ty::list(at))
                } else {
                    (format!("({{ ar_fn {f} = {fc}; {ac} {acc} = {ic}; {head} {acc} = {call}; }} (void){s}; {acc}; }})"), at)
                }
            }
            "each" => {
                arity(n == 2, "2 ingredients (list, spell)")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let (fc, _) = self.fn_arg(&args[1], &[et.clone()], Some(&Ty::Void))?;
                let f = self.tmp();
                let (head, x, _, _) = self.loop_parts(&c, &et)?;
                let call = self.call_fn(&f, &[et.clone()], &Ty::Void, &[x])?;
                (format!("({{ ar_fn {f} = {fc}; {head} {call}; }} }})"), Ty::Void)
            }
            "find" if n == 2 && matches!(self.expr(&args[0], None)?.1, Ty::Str) => {
                let a = self.expr_as(&args[0], &Ty::Str)?;
                let b = self.expr_as(&args[1], &Ty::Str)?;
                (format!("ar_find_str({a}, {b})"), Ty::opt(Ty::Int))
            }
            "any" | "all" | "count" | "find" => {
                arity(n == 2, "2 ingredients (list, test)")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let (fc, _) = self.fn_arg(&args[1], &[et.clone()], Some(&Ty::Bool))?;
                let (f, r) = (self.tmp(), self.tmp());
                let (head, x, _, _) = self.loop_parts(&c, &et)?;
                let call = self.call_fn(&f, &[et.clone()], &Ty::Bool, &[x.clone()])?;
                match name {
                    "any" => (format!("({{ ar_fn {f} = {fc}; bool {r} = false; {head} if ({call}) {{ {r} = true; break; }} }} {r}; }})"), Ty::Bool),
                    "all" => (format!("({{ ar_fn {f} = {fc}; bool {r} = true; {head} if (!{call}) {{ {r} = false; break; }} }} {r}; }})"), Ty::Bool),
                    "count" => (format!("({{ ar_fn {f} = {fc}; int64_t {r} = 0; {head} if ({call}) {r}++; }} {r}; }})"), Ty::Int),
                    _ => {
                        let ot = Ty::opt(et.clone());
                        let oc = self.cty(&ot)?;
                        (format!("({{ ar_fn {f} = {fc}; {oc} {r} = {{0}}; {head} if ({call}) {{ {r}.has = true; {r}.val = {x}; break; }} }} {r}; }})"), ot)
                    }
                }
            }
            "sort" | "sort_desc" => {
                arity(n == 1, "1 ingredient")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let k = self.scalar_kind(&et, name, args[0].pos)?;
                (format!("ar_sorted({c}, {k}, {})", name == "sort_desc"), Ty::list(et))
            }
            "sort_by" | "sort_by_desc" => {
                arity(n == 2, "2 ingredients (list, key)")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let (fc, kt) = self.fn_arg(&args[1], &[et.clone()], None)?;
                let k = kt.kind().ok_or_else(|| ge(format!("sort keys must be int, float, bool or str, not `{}`", kt.name()), args[1].pos))?;
                let (f, keys) = (self.tmp(), self.tmp());
                let (head, x, s, i) = self.loop_parts(&c, &et)?;
                let call = self.call_fn(&f, &[et.clone()], &kt, &[x])?;
                let (kc, ec, er) = (self.cty(&kt)?, self.cty(&et)?, self.eret(&et)?);
                (format!("({{ ar_fn {f} = {fc}; ar_list {keys} = {{0}}; {head} if (!{keys}.b) {keys} = ar_list_alloc({s}.len, sizeof({kc})); AR_LDATA({keys}, {kc})[{i}] = {call}; {keys}.len++; }} ar_sort_by({s}, {keys}, {k}, {}, sizeof({ec}), {er}); }})", name == "sort_by_desc"), Ty::list(et))
            }
            "unique" => {
                arity(n == 1, "1 ingredient")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let k = self.scalar_kind(&et, name, args[0].pos)?;
                (format!("ar_unique({c}, {k})"), Ty::list(et))
            }
            "take" | "drop" => {
                arity(n == 2, "2 ingredients")?;
                let (c, t) = self.arg(&args[0])?;
                let k = self.expr_as(&args[1], &Ty::Int)?;
                let (ha, a, hb, b) = if name == "take" { ("true", "0".to_string(), "true", format!("(({k}) < 0 ? 0 : ({k}))")) } else { ("true", format!("(({k}) < 0 ? 0 : ({k}))"), "false", "0".into()) };
                match &t {
                    Ty::List(e) => {
                        let (ec, er) = (self.cty(e)?, self.eret(e)?);
                        (format!("ar_list_slice({c}, {ha}, {a}, {hb}, {b}, sizeof({ec}), {er})"), t.clone())
                    }
                    Ty::Str => (format!("ar_str_slice({c}, {ha}, {a}, {hb}, {b})"), Ty::Str),
                    t => return Err(ge(format!("`{name}` works on lists and strings, not `{}`", t.name()), args[0].pos)),
                }
            }
            "flatten" => {
                arity(n == 1, "1 ingredient")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let Ty::List(inner) = &et else {
                    return Err(ge(format!("`flatten` needs a list of lists, not `[{}]`", et.name()), args[0].pos));
                };
                let (ec, er) = (self.cty(inner)?, self.eret(inner)?);
                (format!("ar_list_flatten({c}, sizeof({ec}), {er})"), et.clone())
            }
            "chunk" => {
                arity(n == 2, "2 ingredients (list, size)")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let k = self.expr_as(&args[1], &Ty::Int)?;
                let (ec, er) = (self.cty(&et)?, self.eret(&et)?);
                (format!("ar_list_chunk({c}, {k}, sizeof({ec}), {er}, {line})"), Ty::list(Ty::list(et)))
            }
            "zip_with" => {
                arity(n == 3, "3 ingredients (list, list, spell)")?;
                let (a, ea) = self.list_arg(&args[0], name)?;
                let (b, eb) = self.list_arg(&args[1], name)?;
                let (fc, rt) = self.fn_arg(&args[2], &[ea.clone(), eb.clone()], None)?;
                let (f, la, lb, o, i, nn) = (self.tmp(), self.tmp(), self.tmp(), self.tmp(), self.tmp(), self.tmp());
                let (ac, bc, rc) = (self.cty(&ea)?, self.cty(&eb)?, self.cty(&rt)?);
                let call = self.call_fn(&f, &[ea.clone(), eb.clone()], &rt, &[format!("AR_LDATA({la}, {ac})[{i}]"), format!("AR_LDATA({lb}, {bc})[{i}]")])?;
                (format!("({{ ar_fn {f} = {fc}; ar_list {la} = {a}; ar_list {lb} = {b}; int64_t {nn} = {la}.len < {lb}.len ? {la}.len : {lb}.len; ar_list {o} = ar_list_alloc({nn}, sizeof({rc})); for (int64_t {i} = 0; {i} < {nn}; {i}++) AR_LDATA({o}, {rc})[{i}] = {call}; {o}.len = {nn}; {o}; }})"), Ty::list(rt))
            }
            "index_of" => {
                arity(n == 2, "2 ingredients (list, value)")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let k = self.scalar_kind(&et, name, args[0].pos)?;
                let v = self.expr_as(&args[1], &et)?;
                let (tv, i, ec) = (self.tmp(), self.tmp(), self.cty(&et)?);
                let o = self.opt_of(&Ty::Int, &format!("{i} >= 0"), &i)?;
                (format!("({{ {ec} {tv} = {v}; int64_t {i} = ar_index_of({c}, &{tv}, {k}); {o}; }})"), Ty::opt(Ty::Int))
            }
            "range" => {
                arity((1..=3).contains(&n), "1 to 3 ingredients")?;
                let a: Vec<String> = args.iter().map(|a| self.expr_as(a, &Ty::Int)).collect::<R<_>>()?;
                let code = match n {
                    1 => format!("ar_range(0, {}, 1, {line})", a[0]),
                    2 => format!("ar_range({}, {}, 1, {line})", a[0], a[1]),
                    _ => format!("ar_range({}, {}, {}, {line})", a[0], a[1], a[2]),
                };
                (code, Ty::list(Ty::Int))
            }
            "fill" => {
                arity(n == 2, "2 ingredients (count, value)")?;
                let k = self.expr_as(&args[0], &Ty::Int)?;
                let (v, t) = self.arg(&args[1])?;
                if t == Ty::Nothing {
                    return Err(ge("can't tell the type of this value", args[1].pos));
                }
                let (tc, nn, tv, o, i) = (self.cty(&t)?, self.tmp(), self.tmp(), self.tmp(), self.tmp());
                let r = self.retain(tv.clone(), &t)?;
                (format!("({{ int64_t {nn} = {k}; if ({nn} < 0) {nn} = 0; {tc} {tv} = {v}; ar_list {o} = ar_list_alloc({nn}, sizeof({tc})); for (int64_t {i} = 0; {i} < {nn}; {i}++) AR_LDATA({o}, {tc})[{i}] = {r}; {o}.len = {nn}; {o}; }})"), Ty::list(t))
            }
            "linspace" => {
                arity(n == 3, "3 ingredients (from, to, count)")?;
                let a = self.float_arg(&args[0])?;
                let b = self.float_arg(&args[1])?;
                let k = self.expr_as(&args[2], &Ty::Int)?;
                (format!("ar_linspace({a}, {b}, {k})"), Ty::list(Ty::Float))
            }
            "nest" | "nest_list" => {
                arity(n == 3, "3 ingredients (start, times, spell)")?;
                let (x0, t) = self.arg(&args[0])?;
                let x0 = self.retain_if_place(x0, &t, &args[0])?;
                let k = self.expr_as(&args[1], &Ty::Int)?;
                let (fc, _) = self.fn_arg(&args[2], &[t.clone()], Some(&t))?;
                let (f, x, i, o) = (self.tmp(), self.tmp(), self.tmp(), self.tmp());
                let call = self.call_fn(&f, &[t.clone()], &t, &[x.clone()])?;
                let (tc, er) = (self.cty(&t)?, self.eret(&t)?);
                if name == "nest" {
                    (format!("({{ ar_fn {f} = {fc}; {tc} {x} = {x0}; for (int64_t {i} = 0, _n = {k}; {i} < _n; {i}++) {x} = {call}; {x}; }})"), t)
                } else {
                    (format!("({{ ar_fn {f} = {fc}; {tc} {x} = {x0}; ar_list {o} = {{0}}; ar_list_push(&{o}, &{x}, sizeof({tc}), {er}); for (int64_t {i} = 0, _n = {k}; {i} < _n; {i}++) {{ {x} = {call}; ar_list_push(&{o}, &{x}, sizeof({tc}), {er}); }} {o}; }})"), Ty::list(t))
                }
            }
            "tally" => {
                arity(n == 1, "1 ingredient")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                if !et.is_map_key() {
                    return Err(ge(format!("`tally` counts ints or strings, not `{}`", et.name()), args[0].pos));
                }
                let (m, md, ec) = (self.tmp(), self.mapdesc(&et, &Ty::Int)?, self.cty(&et)?);
                let (head, x, _, _) = self.loop_parts(&c, &et)?;
                let _ = ec;
                (format!("({{ ar_map {m} = {{0}}; {head} (*(int64_t *)ar_map_slot(&{m}, &{x}, {md}))++; }} {m}; }})"), Ty::map(et, Ty::Int))
            }
            "group_by" => {
                arity(n == 2, "2 ingredients (list, key)")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let (fc, kt) = self.fn_arg(&args[1], &[et.clone()], None)?;
                if !kt.is_map_key() {
                    return Err(ge(format!("group keys must be int or str, not `{}`", kt.name()), args[1].pos));
                }
                let lt = Ty::list(et.clone());
                let (f, m, kv, md, ec, kc, er) = (self.tmp(), self.tmp(), self.tmp(), self.mapdesc(&kt, &lt)?, self.cty(&et)?, self.cty(&kt)?, self.eret(&et)?);
                let (head, x, _, _) = self.loop_parts(&c, &et)?;
                let call = self.call_fn(&f, &[et.clone()], &kt, &[x.clone()])?;
                let rx = self.retain(x.clone(), &et)?;
                (format!("({{ ar_fn {f} = {fc}; ar_map {m} = {{0}}; {head} {kc} {kv} = {call}; {ec} _e = {rx}; ar_list_push((ar_list *)ar_map_slot(&{m}, &{kv}, {md}), &_e, sizeof({ec}), {er}); }} {m}; }})"), Ty::map(kt, lt))
            }

            // ---------- stats ----------
            "sum" | "sigma" | "product" => {
                arity(n == 1, "1 ingredient")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let prod = name == "product";
                match et {
                    Ty::Int => (format!("ar_{}_i({c})", if prod { "prod" } else { "sum" }), Ty::Int),
                    Ty::Float => (format!("ar_{}_f({c})", if prod { "prod" } else { "sum" }), Ty::Float),
                    Ty::Bool if !prod => (format!("ar_sum_b({c})"), Ty::Int),
                    t => return Err(ge(format!("`{name}` needs numbers, not `[{}]`", t.name()), args[0].pos)),
                }
            }
            "mean" | "median" | "mid" | "stddev" | "variance" | "percentile" => {
                arity(n == if name == "percentile" { 2 } else { 1 }, if name == "percentile" { "2 ingredients (list, p)" } else { "1 ingredient" })?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let k = self.num_kind(&et, name, args[0].pos)?;
                let which = match name {
                    "mean" => "AR_MEAN",
                    "median" | "mid" => "AR_MEDIAN",
                    "stddev" => "AR_STDDEV",
                    "variance" => "AR_VARIANCE",
                    _ => "AR_PERCENTILE",
                };
                let p = if n == 2 { self.float_arg(&args[1])? } else { "0".into() };
                (format!("ar_stat({c}, {k}, {which}, {p}, {line})"), Ty::Float)
            }
            "cumsum" | "diff" => {
                arity(n == 1, "1 ingredient")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                self.num_kind(&et, name, args[0].pos)?;
                let (s, o, i, acc, ec) = (self.tmp(), self.tmp(), self.tmp(), self.tmp(), self.cty(&et)?);
                if name == "cumsum" {
                    (format!("({{ ar_list {s} = {c}; ar_list {o} = ar_list_alloc({s}.len, sizeof({ec})); {ec} {acc} = 0; for (int64_t {i} = 0; {i} < {s}.len; {i}++) {{ {acc} += AR_LDATA({s}, {ec})[{i}]; AR_LDATA({o}, {ec})[{i}] = {acc}; }} {o}.len = {s}.len; {o}; }})"), Ty::list(et))
                } else {
                    (format!("({{ ar_list {s} = {c}; int64_t _n = {s}.len > 1 ? {s}.len - 1 : 0; ar_list {o} = ar_list_alloc(_n, sizeof({ec})); for (int64_t {i} = 0; {i} < _n; {i}++) AR_LDATA({o}, {ec})[{i}] = AR_LDATA({s}, {ec})[{i} + 1] - AR_LDATA({s}, {ec})[{i}]; {o}.len = _n; {o}; }})"), Ty::list(et))
                }
            }
            "normalize" => {
                arity(n == 1, "1 ingredient")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let k = self.num_kind(&et, name, args[0].pos)?;
                let (s, o, i) = (self.tmp(), self.tmp(), self.tmp());
                (format!("({{ ar_list {s} = {c}; double _lo = INFINITY, _hi = -INFINITY; for (int64_t {i} = 0; {i} < {s}.len; {i}++) {{ double _v = ar_num_at({s}, {i}, {k}); if (_v < _lo) _lo = _v; if (_v > _hi) _hi = _v; }} ar_list {o} = ar_list_alloc({s}.len, sizeof(double)); for (int64_t {i} = 0; {i} < {s}.len; {i}++) AR_LDATA({o}, double)[{i}] = _hi > _lo ? (ar_num_at({s}, {i}, {k}) - _lo) / (_hi - _lo) : 0.0; {o}.len = {s}.len; {o}; }})"), Ty::list(Ty::Float))
            }
            "dot" => {
                arity(n == 2, "2 ingredients")?;
                let (a, ea) = self.list_arg(&args[0], name)?;
                let b = self.expr_as(&args[1], &Ty::list(ea.clone()))?;
                self.num_kind(&ea, name, args[0].pos)?;
                let (la, lb, i, acc, ec) = (self.tmp(), self.tmp(), self.tmp(), self.tmp(), self.cty(&ea)?);
                (format!("({{ ar_list {la} = {a}; ar_list {lb} = {b}; ar_same_len({la}.len, {lb}.len, {line}); {ec} {acc} = 0; for (int64_t {i} = 0; {i} < {la}.len; {i}++) {acc} += AR_LDATA({la}, {ec})[{i}] * AR_LDATA({lb}, {ec})[{i}]; {acc}; }})"), ea)
            }
            "sus" => {
                arity(n == 1, "1 ingredient")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let k = self.num_kind(&et, name, args[0].pos)?;
                (format!("ar_sus({c}, {k})"), Ty::list(et))
            }
            "cook" => {
                arity(n == 1, "1 ingredient")?;
                let (c, et) = self.list_arg(&args[0], name)?;
                let (ec, er) = (self.cty(&et)?, self.eret(&et)?);
                (format!("ar_list_shuffled({c}, sizeof({ec}), {er})"), Ty::list(et))
            }

            // ---------- maps ----------
            "keys" | "values" => {
                arity(n == 1, "1 ingredient")?;
                let (c, t) = self.arg(&args[0])?;
                let Ty::Map(k, v) = &t else {
                    return Err(ge(format!("`{name}` works on maps, not `{}`", t.name()), args[0].pos));
                };
                let md = self.mapdesc(k, v)?;
                let rt = if name == "keys" { (**k).clone() } else { (**v).clone() };
                (format!("ar_map_{name}({c}, {md})"), Ty::list(rt))
            }

            // ---------- data & io ----------
            "read_file" | "read_lines" | "read_csv" => {
                arity(n == 1, "1 ingredient (a path)")?;
                let p = self.expr_as(&args[0], &Ty::Str)?;
                let t = match name {
                    "read_file" => Ty::res(Ty::Str),
                    "read_lines" => Ty::res(Ty::list(Ty::Str)),
                    _ => Ty::res(Ty::list(Ty::list(Ty::Str))),
                };
                (format!("ar_{name}({p})"), t)
            }
            "write_file" | "append_file" => {
                arity(n == 2, "2 ingredients (path, text)")?;
                let p = self.expr_as(&args[0], &Ty::Str)?;
                let (c, t) = self.arg(&args[1])?;
                let s = self.display(c, &t, args[1].pos)?;
                (format!("ar_write_file({p}, {s}, {})", name == "append_file"), Ty::res(Ty::Void))
            }
            "parse_csv" => {
                arity(n == 1, "1 ingredient")?;
                (format!("ar_parse_csv({})", self.expr_as(&args[0], &Ty::Str)?), Ty::list(Ty::list(Ty::Str)))
            }
            "to_csv" | "table" => {
                arity(n == 1, "1 ingredient (rows)")?;
                let (c, t) = self.arg(&args[0])?;
                let rows = self.rows_as_text(c, &t, name, args[0].pos)?;
                if name == "table" {
                    (format!("ar_table({rows})"), Ty::Void)
                } else {
                    (format!("ar_to_csv({rows})"), Ty::Str)
                }
            }
            "bars" => {
                arity(n == 2, "2 ingredients (labels, values)")?;
                let (lc, lt) = self.list_arg(&args[0], name)?;
                let lc = if lt == Ty::Str {
                    lc
                } else {
                    let x = self.tmp();
                    let d = self.display(x.clone(), &lt, pos)?;
                    self.map_list(&lc, &lt, &Ty::Str, &x, &d)?
                };
                let (vc, vt) = self.list_arg(&args[1], name)?;
                let k = self.num_kind(&vt, name, args[1].pos)?;
                (format!("ar_bars({lc}, {vc}, {k})"), Ty::Void)
            }
            "exists" => {
                arity(n == 1, "1 ingredient (a path)")?;
                (format!("ar_file_exists({})", self.expr_as(&args[0], &Ty::Str)?), Ty::Bool)
            }
            "input" => {
                arity(n == 0, "no ingredients")?;
                ("ar_input()".into(), Ty::opt(Ty::Str))
            }
            "args" => {
                arity(n == 0, "no ingredients")?;
                ("ar_args()".into(), Ty::list(Ty::Str))
            }
            "env" => {
                arity(n == 1, "1 ingredient")?;
                (format!("ar_env({})", self.expr_as(&args[0], &Ty::Str)?), Ty::opt(Ty::Str))
            }
            "exit" => {
                arity(n <= 1, "0 or 1 ingredients")?;
                let c = if n == 1 { self.expr_as(&args[0], &Ty::Int)? } else { "0".into() };
                (format!("ar_exit({c})"), Ty::Void)
            }
            "now" | "clock" => {
                arity(n == 0, "no ingredients")?;
                (format!("ar_{name}()"), Ty::Float)
            }
            "sleep" | "touch_grass" => {
                arity(n == 1, "1 ingredient (milliseconds)")?;
                let ms = self.expr_as(&args[0], &Ty::Int)?;
                if name == "sleep" {
                    (format!("ar_sleep_ms({ms})"), Ty::Void)
                } else {
                    (format!("({{ ar_eprint(AR_LIT(\"\\xf0\\x9f\\x8c\\xb1 touching grass...\")); ar_sleep_ms({ms}); }})"), Ty::Void)
                }
            }

            // ---------- the important ones ----------
            "Tatted" => {
                arity(n <= 1, "0 or 1 ingredients")?;
                if n == 0 {
                    ("ar_tatted_flash()".into(), Ty::Void)
                } else {
                    let (c, t) = self.arg(&args[0])?;
                    let s = self.display(c, &t, args[0].pos)?;
                    (format!("ar_tatted({s})"), Ty::Str)
                }
            }
            "fr" => {
                arity(n == 1, "1 ingredient")?;
                let (c, t) = self.arg(&args[0])?;
                let v = self.tmp();
                let tc = self.cty(&t)?;
                let r = self.inner_repr(v.clone(), &t, args[0].pos)?;
                let label = c_lit(&format!("\u{1F50D} fr fr (line {line}): "));
                (format!("({{ {tc} {v} = {c}; ar_eprint(ar_concat({label}, {r})); {v}; }})"), t)
            }
            "no_cap" => {
                arity(n == 1 || n == 2, "1 or 2 ingredients (test, message)")?;
                let c = self.expr_as(&args[0], &Ty::Bool)?;
                let msg = if n == 2 {
                    let (m, mt) = self.arg(&args[1])?;
                    self.display(m, &mt, args[1].pos)?
                } else {
                    c_lit("that's cap")
                };
                (format!("ar_no_cap({c}, {msg}, {line})"), Ty::Void)
            }
            "skill_issue" | "bruh" => {
                arity(n == 1, "1 ingredient (a message)")?;
                let (m, mt) = self.arg(&args[0])?;
                let msg = self.display(m, &mt, args[0].pos)?;
                (format!("ar_{name}({msg}, {line})"), Ty::Void)
            }
            "vibe_check" => {
                arity(n == 0, "no ingredients")?;
                ("((ar_rand_u64() & 1) != 0)".into(), Ty::Bool)
            }
            "mog" => {
                // `mog(a, b)`: whoever mogs the other wins. Numbers by size, everything else by aura.
                arity(n == 2, "2 ingredients")?;
                let (ac, at) = self.arg(&args[0])?;
                let bc = self.expr_as(&args[1], &at)?;
                let (x, y, w, win, lose) = (self.tmp(), self.tmp(), self.tmp(), self.tmp(), self.tmp());
                let tc = self.cty(&at)?;
                let cond = if at.is_num() {
                    format!("{x} >= {y}")
                } else {
                    let (rx, ry) = (self.inner_repr(x.clone(), &at, pos)?, self.inner_repr(y.clone(), &at, pos)?);
                    format!("ar_aura({rx}) >= ar_aura({ry})")
                };
                let (dw, dl) = (self.display(win.clone(), &at, pos)?, self.display(lose.clone(), &at, pos)?);
                let msg = format!("ar_concat(ar_concat(ar_concat(AR_LIT(\"\\xf0\\x9f\\x97\\xbf \"), {dw}), AR_LIT(\" mogs \")), {dl})");
                (format!("({{ {tc} {x} = {ac}; {tc} {y} = {bc}; bool {w} = {cond}; {tc} {win} = {w} ? {x} : {y}; {tc} {lose} = {w} ? {y} : {x}; ar_eprint({msg}); {win}; }})"), at)
            }
            "yap" => {
                arity(n == 1, "1 ingredient (how many words)")?;
                (format!("ar_yap({})", self.expr_as(&args[0], &Ty::Int)?), Ty::Str)
            }
            "aura" => {
                arity(n == 1, "1 ingredient")?;
                let (c, t) = self.arg(&args[0])?;
                let r = self.inner_repr(c, &t, args[0].pos)?;
                (format!("ar_aura({r})"), Ty::Int)
            }
            "bet" => {
                arity(n == 0, "no ingredients")?;
                ("({ ar_print(AR_LIT(\"bet.\"), true); true; })".into(), Ty::Bool)
            }
            "ratio" => {
                arity(n == 2, "2 ingredients")?;
                let a = self.float_arg(&args[0])?;
                let b = self.float_arg(&args[1])?;
                (format!("(100.0 * ({a}) / ({b}))"), Ty::Float)
            }
            _ => unreachable!("builtin `{name}` is listed but not implemented"),
        };
        Ok(Some(r))
    }
}

fn self_membership(c: &mut Compiler, needle: String, nt: &Ty, hay: String, ht: &Ty, pos: Pos) -> R<(String, Ty)> {
    let v = c.tmp();
    Ok(match ht {
        Ty::List(e) if **e == *nt && nt.kind().is_some() => {
            let ec = c.cty(nt)?;
            (format!("({{ {ec} {v} = {needle}; ar_index_of({hay}, &{v}, {}) >= 0; }})", nt.kind().unwrap()), Ty::Bool)
        }
        Ty::Map(k, val) if **k == *nt => {
            let (kc, md) = (c.cty(k)?, c.mapdesc(k, val)?);
            (format!("({{ {kc} {v} = {needle}; ar_map_get({hay}, &{v}, {md}) != NULL; }})"), Ty::Bool)
        }
        Ty::Str if *nt == Ty::Str => (format!("ar_contains_str({hay}, {needle})"), Ty::Bool),
        _ => return Err(ge(format!("can't check if a `{}` is in a `{}`", nt.name(), ht.name()), pos)),
    })
}

#[allow(dead_code)]
fn _mode_used(m: Mode) -> bool {
    m == Mode::Json
}
