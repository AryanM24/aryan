//! Type checker + C code generator, in one pass.
//!
//! Every expression compiles to a (C code string, Aryan type) pair. Things like
//! `try`, `??` and the list builtins need temporaries, so they use GNU C
//! "statement expressions" `({ ...; value; })`, which gcc and clang support.
//!
//!   mod.rs      - program structure, types, scopes, statements
//!   expr.rs     - expressions, operators, lambdas, indexing
//!   builtins.rs - the standard library
//!   repr.rs     - turning values into text / JSON / tables

mod builtins;
mod expr;
mod repr;

use crate::ast::*;
use crate::error::{did_you_mean, habit, AryanError, Pos};
use crate::types::Ty;
use std::collections::{HashMap, HashSet};

pub(crate) type R<T> = Result<T, AryanError>;

const RUNTIME: &str = concat!(
    include_str!("../runtime/core.c"),
    include_str!("../runtime/list.c"),
    include_str!("../runtime/map.c"),
    include_str!("../runtime/text.c"),
    include_str!("../runtime/data.c"),
    include_str!("../runtime/io.c"),
    include_str!("../runtime/jokes.c"),
);

pub(crate) fn ge(msg: impl Into<String>, pos: Pos) -> AryanError {
    AryanError::new(msg, pos)
}

/// Turn a Rust string into a C `ar_str` literal.
pub(crate) fn c_lit(s: &str) -> String {
    let mut o = String::from("AR_STR(\"");
    for b in s.bytes() {
        match b {
            b'"' => o += "\\\"",
            b'\\' => o += "\\\\",
            b'?' => o += "\\?",
            0x20..=0x7e => o.push(b as char),
            _ => o += &format!("\\{b:03o}"),
        }
    }
    o += &format!("\", {})", s.len());
    o
}

#[derive(Clone)]
pub(crate) struct Sig {
    pub params: Vec<Ty>,
    pub ret: Ty,
}

#[derive(Clone)]
pub(crate) struct StructInfo {
    pub fields: Vec<(String, Ty)>,
    pub pos: Pos,
}

#[derive(Clone)]
struct Local {
    cname: String,
    ty: Ty,
    mutable: bool,
    /// owns its value outright (a `summon`/`brew`/parameter), so `yeet x` can move it.
    /// Loop variables and `peek` bindings point into a collection and must be copied.
    owned: bool,
}

struct Capture {
    name: String,
    field: String,
    outer: String,
    ty: Ty,
}

#[derive(Default)]
struct Frame {
    scopes: Vec<HashMap<String, Local>>,
    captures: Vec<Capture>,
}

/// The result of looking up a name.
pub(crate) struct VarRef {
    pub cname: String,
    pub ty: Ty,
    pub mutable: bool,
    /// a plain local of the current spell (not captured by a lambda)
    pub own_local: bool,
}

pub struct Compiler {
    /// names whose block ended, for the "it was created inside a block" hint
    gone: HashSet<String>,
    structs: HashMap<String, StructInfo>,
    funcs: HashMap<String, Sig>,
    pending: HashSet<String>,
    frames: Vec<Frame>,
    counter: usize,
    cur_ret: Ty,
    inferring: bool,
    lambda_depth: usize,
    loop_depth: usize,
    defined: HashSet<Ty>,
    visiting: HashSet<String>,
    typedefs: String,
    protos: String,
    helpers: String,
    lambdas: String,
    done: HashSet<String>,
    out: String,
    indent: usize,
}

fn always_returns(b: &Block) -> bool {
    b.iter().any(|s| match s {
        Stmt::Yeet(..) | Stmt::Oops(..) => true,
        Stmt::Expr(Expr { kind: ExprKind::Call(n, _), .. }) => matches!(n.as_str(), "exit" | "skill_issue"),
        Stmt::If { then, els: Some(e), .. } => always_returns(then) && always_returns(e),
        Stmt::Peek { then, els: Some(e), .. } => always_returns(then) && always_returns(e),
        Stmt::While { cond: Expr { kind: ExprKind::Bool(true), .. }, body } => !contains_break(body),
        _ => false,
    })
}

fn contains_break(b: &Block) -> bool {
    b.iter().any(|s| match s {
        Stmt::Break(_) => true,
        Stmt::If { then, els, .. } | Stmt::Peek { then, els, .. } => {
            contains_break(then) || els.as_ref().is_some_and(contains_break)
        }
        _ => false, // breaks inside nested loops belong to those loops
    })
}

pub fn compile(prog: &Program) -> R<String> {
    let mut c = Compiler {
        gone: HashSet::new(),
        structs: HashMap::new(),
        funcs: HashMap::new(),
        pending: HashSet::new(),
        frames: vec![],
        counter: 0,
        cur_ret: Ty::Void,
        inferring: false,
        lambda_depth: 0,
        loop_depth: 0,
        defined: HashSet::new(),
        visiting: HashSet::new(),
        typedefs: String::new(),
        protos: String::new(),
        helpers: String::new(),
        lambdas: String::new(),
        done: HashSet::new(),
        out: String::new(),
        indent: 0,
    };
    // shapes the runtime already defines
    for t in [
        Ty::opt(Ty::Int),
        Ty::opt(Ty::Float),
        Ty::opt(Ty::Str),
        Ty::res(Ty::Int),
        Ty::res(Ty::Float),
        Ty::res(Ty::Str),
        Ty::res(Ty::Void),
        Ty::res(Ty::list(Ty::Str)),
        Ty::res(Ty::list(Ty::list(Ty::Str))),
    ] {
        c.defined.insert(t);
    }

    // 1. critters: names first (so fields can mention later critters), then fields, then C structs
    for s in &prog.structs {
        if !s.name.starts_with(|ch: char| ch.is_ascii_uppercase()) {
            let cap = s.name[..1].to_uppercase() + &s.name[1..];
            return Err(ge(format!("critter names must be Capitalized: `{}`", s.name), s.pos)
                .hint(format!("try `critter {cap}`")));
        }
        if c.structs.contains_key(&s.name) {
            return Err(ge(format!("there's already a critter called `{}`", s.name), s.pos));
        }
        c.structs.insert(s.name.clone(), StructInfo { fields: vec![], pos: s.pos });
    }
    for s in &prog.structs {
        let mut fields = vec![];
        let mut seen = HashSet::new();
        for f in &s.fields {
            if !seen.insert(f.name.clone()) {
                return Err(ge(format!("critter `{}` has two fields called `{}`", s.name, f.name), f.pos));
            }
            fields.push((f.name.clone(), c.resolve(&f.ty)?));
        }
        c.structs.get_mut(&s.name).unwrap().fields = fields;
    }
    for s in &prog.structs {
        c.ensure_type(&Ty::Struct(s.name.clone()))?;
    }

    // 2. spells. Top-level code becomes `spell main() -> !`.
    let mut funcs = prog.funcs.clone();
    if prog.script.is_empty() && !funcs.iter().any(|f| f.name == "main") {
        // a file of only spells and critters (a library): nothing to run
        funcs.push(Func { name: "main".into(), params: vec![], ret: None, body: vec![], pos: Pos { line: 1, col: 1 }, arrow: false });
    }
    if !prog.script.is_empty() {
        if let Some(m) = funcs.iter().find(|f| f.name == "main") {
            return Err(ge("this file has top-level code *and* a `spell main()` - pick one", m.pos)
                .hint("either delete `spell main()` and keep the code at the top level, or move it all into main"));
        }
        funcs.push(Func {
            name: "main".into(),
            params: vec![],
            ret: Some(TypeExpr::Res(None)),
            body: prog.script.clone(),
            pos: Pos { line: 1, col: 1 },
            arrow: false,
        });
    }
    let mut seen = HashSet::new();
    for f in &funcs {
        if !seen.insert(f.name.clone()) {
            return Err(ge(format!("there's already a spell called `{}`", f.name), f.pos)
                .hint("aryan has no overloading - give it a different name"));
        }
    }
    let mut param_tys = HashMap::new();
    for f in &funcs {
        let params = f.params.iter().map(|p| c.resolve(&p.ty)).collect::<R<Vec<_>>>()?;
        for t in &params {
            c.ensure_type(t)?;
        }
        match &f.ret {
            Some(t) => {
                let ret = c.resolve(t)?;
                c.ensure_type(&ret)?;
                c.funcs.insert(f.name.clone(), Sig { params: params.clone(), ret });
            }
            None if !f.arrow => {
                c.funcs.insert(f.name.clone(), Sig { params: params.clone(), ret: Ty::Void });
            }
            None => {
                c.pending.insert(f.name.clone());
            }
        }
        param_tys.insert(f.name.clone(), params);
    }
    // `spell f(x: int) => expr` without `->`: infer the return type, in order
    for f in &funcs {
        if c.pending.contains(&f.name) {
            let params = param_tys[&f.name].clone();
            let ret = c.infer_ret(f, &params)?;
            c.ensure_type(&ret)?;
            c.pending.remove(&f.name);
            c.funcs.insert(f.name.clone(), Sig { params, ret });
        }
    }
    let Some(main) = c.funcs.get("main").cloned() else {
        return Err(ge("this program has no code to run", Pos { line: 1, col: 1 })
            .hint("write some code at the top level, like:\n\nshout(\"hello from aryan\")"));
    };
    if !main.params.is_empty() {
        return Err(ge("`main` takes no ingredients", funcs.iter().find(|f| f.name == "main").unwrap().pos)
            .hint("read command line arguments with `args()`"));
    }
    if main.ret != Ty::Void && !main.ret.is_void_res() {
        return Err(ge(format!("`main` can't return `{}`", main.ret.name()), funcs.iter().find(|f| f.name == "main").unwrap().pos)
            .hint("write `spell main()` or `spell main() -> !` (if it can fail)"));
    }

    // 3. bodies
    let mut protos = String::new();
    for f in &funcs {
        let sig = &c.funcs[&f.name];
        let ps: Vec<String> = sig.params.iter().map(|t| t.c()).collect();
        let ps = if ps.is_empty() { "void".to_string() } else { ps.join(", ") };
        protos += &format!("static {} g_{}({});\n", sig.ret.c(), f.name, ps);
    }
    for f in &funcs {
        c.func(f)?;
    }

    let call_main = if main.ret == Ty::Void {
        "    g_main();\n".to_string()
    } else {
        "    res_void r = g_main();\n    if (!r.ok) {\n        fflush(stdout);\n        fprintf(stderr, \"\\n\\xf0\\x9f\\x92\\xa5 main oopsed: %.*s\\n\", (int)r.err.len, r.err.ptr);\n        return 1;\n    }\n".to_string()
    };
    let entry = format!(
        "int main(int argc, char **argv) {{\n    ar_install_crash_handler();\n    ar_argc = argc;\n    ar_argv = argv;\n    static char outbuf[1 << 16];\n    setvbuf(stdout, outbuf, _IOFBF, sizeof outbuf);\n{call_main}    fflush(stdout);\n    return 0;\n}}\n"
    );
    Ok(format!(
        "{RUNTIME}\n/* ---- types ---- */\n{}\n/* ---- prototypes ---- */\n{protos}{}\n/* ---- helpers ---- */\n{}\n/* ---- lambdas ---- */\n{}\n/* ---- spells ---- */\n{}{entry}",
        c.typedefs, c.protos, c.helpers, c.lambdas, c.out
    ))
}

impl Compiler {
    // ---------- types ----------

    pub(crate) fn resolve(&self, t: &TypeExpr) -> R<Ty> {
        Ok(match t {
            TypeExpr::Named(n, pos) => match n.as_str() {
                "int" => Ty::Int,
                "float" => Ty::Float,
                "bool" => Ty::Bool,
                "str" => Ty::Str,
                _ if self.structs.contains_key(n) => Ty::Struct(n.clone()),
                _ => {
                    let hint = match n.as_str() {
                        "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" | "usize" | "isize"
                        | "integer" | "long" => Some("aryan only has `int` (64-bit)".to_string()),
                        "f32" | "f64" | "double" | "number" => Some("use `float`".into()),
                        "String" | "string" | "char" => Some("use `str`".into()),
                        "boolean" => Some("use `bool`".into()),
                        "list" | "array" | "Vec" | "List" => Some("list types are written `[int]`".into()),
                        "dict" | "map" | "HashMap" | "Map" => Some("map types are written `{str: int}`".into()),
                        "void" | "unit" | "None" | "nothing" => {
                            Some("spells that return nothing just leave out the `->`".into())
                        }
                        _ => did_you_mean(
                            n,
                            ["int", "float", "bool", "str"].into_iter().chain(self.structs.keys().map(|s| s.as_str())),
                        ),
                    };
                    let e = ge(format!("unknown type `{n}`"), *pos);
                    return Err(match hint {
                        Some(h) => e.hint(h),
                        None => e,
                    });
                }
            },
            TypeExpr::Opt(i) => Ty::opt(self.resolve(i)?),
            TypeExpr::Res(None) => Ty::res(Ty::Void),
            TypeExpr::Res(Some(i)) => Ty::res(self.resolve(i)?),
            TypeExpr::List(i) => Ty::list(self.resolve(i)?),
            TypeExpr::Map(k, v) => {
                let kt = self.resolve(k)?;
                if !kt.is_map_key() {
                    let pos = match &**k {
                        TypeExpr::Named(_, p) => *p,
                        _ => Pos { line: 1, col: 1 },
                    };
                    return Err(ge(format!("map keys must be `int` or `str`, not `{}`", kt.name()), pos));
                }
                Ty::map(kt, self.resolve(v)?)
            }
            TypeExpr::Fn(ps, r) => Ty::Fn(
                ps.iter().map(|p| self.resolve(p)).collect::<R<Vec<_>>>()?,
                Box::new(match r {
                    Some(r) => self.resolve(r)?,
                    None => Ty::Void,
                }),
            ),
        })
    }

    /// Emit the C typedef for `t` (and everything it depends on), once.
    pub(crate) fn ensure_type(&mut self, t: &Ty) -> R<()> {
        if self.defined.contains(t) {
            return Ok(());
        }
        match t {
            Ty::Struct(n) => {
                let info = self.structs[n].clone();
                if !self.visiting.insert(n.clone()) {
                    return Err(ge(format!("critter `{n}` contains itself, so it would be infinitely big"), info.pos)
                        .hint("put it in a list instead, like `children: [Node]`"));
                }
                for (_, ft) in &info.fields {
                    if !matches!(ft, Ty::List(_) | Ty::Map(..) | Ty::Fn(..)) {
                        self.ensure_type(ft)?;
                    }
                }
                self.visiting.remove(n);
                let mut fields: String = info.fields.iter().map(|(f, ft)| format!("    {} f_{f};\n", ft.c())).collect();
                if fields.is_empty() {
                    fields = "    char _empty;\n".into();
                }
                self.typedefs += &format!("typedef struct {{\n{fields}}} S_{n};\n");
            }
            Ty::Opt(i) => {
                self.ensure_type(i)?;
                self.typedefs += &format!("typedef struct {{ bool has; {} val; }} {};\n", i.c(), t.mangle());
            }
            Ty::Res(i) => {
                self.ensure_type(i)?;
                self.typedefs += &format!("typedef struct {{ bool ok; {} val; ar_str err; }} {};\n", i.c(), t.mangle());
            }
            Ty::List(_) | Ty::Map(..) | Ty::Fn(..) => {} // all share one C type each
            _ => return Ok(()),
        }
        self.defined.insert(t.clone());
        Ok(())
    }

    pub(crate) fn cty(&mut self, t: &Ty) -> R<String> {
        self.ensure_type(t)?;
        Ok(t.c())
    }

    // ---------- copy-on-write bookkeeping ----------

    /// Does a value of this type hold (shared) heap buffers?
    pub(crate) fn has_heap(&self, t: &Ty) -> bool {
        match t {
            Ty::List(_) | Ty::Map(..) => true,
            Ty::Opt(i) | Ty::Res(i) => self.has_heap(i),
            Ty::Struct(n) => self.structs[n].fields.iter().any(|(_, ft)| self.has_heap(ft)),
            _ => false,
        }
    }

    /// Code that marks a copy of `code` as an extra owner of its buffers.
    pub(crate) fn retain(&mut self, code: String, t: &Ty) -> R<String> {
        if !self.has_heap(t) {
            return Ok(code);
        }
        Ok(match t {
            Ty::List(_) => format!("ar_list_retain({code})"),
            Ty::Map(..) => format!("ar_map_retain({code})"),
            _ => {
                let name = format!("retain_{}", t.mangle());
                if self.done.insert(name.clone()) {
                    let ct = self.cty(t)?;
                    let body = match t {
                        Ty::Struct(n) => {
                            let mut b = String::new();
                            for (f, ft) in self.structs[n].fields.clone() {
                                if self.has_heap(&ft) {
                                    b += &format!("    v.f_{f} = {};\n", self.retain(format!("v.f_{f}"), &ft)?);
                                }
                            }
                            b
                        }
                        Ty::Opt(i) => format!("    if (v.has) v.val = {};\n", self.retain("v.val".into(), i)?),
                        Ty::Res(i) => format!("    if (v.ok) v.val = {};\n", self.retain("v.val".into(), i)?),
                        _ => unreachable!(),
                    };
                    self.protos += &format!("static {ct} {name}({ct} v);\n");
                    self.helpers += &format!("static {ct} {name}({ct} v) {{\n{body}    return v;\n}}\n");
                }
                format!("{name}({code})")
            }
        })
    }

    /// Retain only when the expression reads an existing value (a "place").
    pub(crate) fn retain_if_place(&mut self, code: String, t: &Ty, e: &Expr) -> R<String> {
        if expr::is_place(e) {
            self.retain(code, t)
        } else {
            Ok(code)
        }
    }

    /// Name of a C callback that retains one element of type `t` in place (or NULL).
    pub(crate) fn eret(&mut self, t: &Ty) -> R<String> {
        if !self.has_heap(t) {
            return Ok("NULL".into());
        }
        let name = format!("eret_{}", t.mangle());
        if self.done.insert(name.clone()) {
            let ct = self.cty(t)?;
            let r = self.retain(format!("*({ct} *)p"), t)?;
            self.protos += &format!("static void {name}(void *p);\n");
            self.helpers += &format!("static void {name}(void *p) {{ *({ct} *)p = {r}; }}\n");
        }
        Ok(name)
    }

    /// Pointer to the static descriptor for maps of this shape.
    pub(crate) fn mapdesc(&mut self, k: &Ty, v: &Ty) -> R<String> {
        let name = format!("md_{}", Ty::map(k.clone(), v.clone()).mangle());
        if self.done.insert(name.clone()) {
            let vr = self.eret(v)?;
            let vc = self.cty(v)?;
            self.protos += &format!("static const ar_mapdesc {name} = {{{}, sizeof({vc}), {vr}}};\n", k.kind().unwrap());
        }
        Ok(format!("&{name}"))
    }

    // ---------- scopes ----------

    fn begin_fn(&mut self, ret: Ty) {
        self.cur_ret = ret;
        self.loop_depth = 0;
        self.frames = vec![Frame { scopes: vec![HashMap::new()], captures: vec![] }];
    }

    pub(crate) fn push_scope(&mut self) {
        self.frames.last_mut().unwrap().scopes.push(HashMap::new());
    }
    pub(crate) fn pop_scope(&mut self) {
        if let Some(scope) = self.frames.last_mut().unwrap().scopes.pop() {
            self.gone.extend(scope.into_keys().filter(|n| !n.starts_with("__")));
        }
    }

    pub(crate) fn lookup(&mut self, name: &str) -> Option<VarRef> {
        let k = self.frames.len().checked_sub(1)?;
        self.lookup_in(k, name)
    }

    fn lookup_in(&mut self, k: usize, name: &str) -> Option<VarRef> {
        let frame = &self.frames[k];
        if let Some(l) = frame.scopes.iter().rev().find_map(|s| s.get(name)) {
            return Some(VarRef { cname: l.cname.clone(), ty: l.ty.clone(), mutable: l.mutable, own_local: l.owned });
        }
        if let Some(c) = frame.captures.iter().find(|c| c.name == name) {
            return Some(VarRef { cname: format!("_env->{}", c.field), ty: c.ty.clone(), mutable: false, own_local: false });
        }
        if k == 0 {
            return None;
        }
        let outer = self.lookup_in(k - 1, name)?;
        let field = format!("c_{name}");
        self.frames[k].captures.push(Capture { name: name.into(), field: field.clone(), outer: outer.cname, ty: outer.ty.clone() });
        Some(VarRef { cname: format!("_env->{field}"), ty: outer.ty, mutable: false, own_local: false })
    }

    pub(crate) fn declare(&mut self, name: &str, ty: Ty, mutable: bool) -> String {
        self.counter += 1;
        let cname = format!("{name}_{}", self.counter);
        let scope = self.frames.last_mut().unwrap().scopes.last_mut().unwrap();
        scope.insert(name.to_string(), Local { cname: cname.clone(), ty, mutable, owned: true });
        cname
    }

    /// Another name for an existing C variable (used for repeated `_` placeholders).
    pub(crate) fn alias_local(&mut self, name: &str, cname: &str, ty: Ty) {
        let scope = self.frames.last_mut().unwrap().scopes.last_mut().unwrap();
        scope.insert(name.to_string(), Local { cname: cname.to_string(), ty, mutable: false, owned: false });
    }

    /// A binding that views a value stored somewhere else (loop variables, `peek`).
    pub(crate) fn declare_view(&mut self, name: &str, ty: Ty) -> String {
        let cname = self.declare(name, ty, false);
        let scope = self.frames.last_mut().unwrap().scopes.last_mut().unwrap();
        scope.get_mut(name).unwrap().owned = false;
        cname
    }

    pub(crate) fn tmp(&mut self) -> String {
        self.counter += 1;
        format!("_t{}", self.counter)
    }

    fn line(&mut self, s: &str) {
        for _ in 0..self.indent {
            self.out += "    ";
        }
        self.out += s;
        self.out.push('\n');
    }

    pub(crate) fn visible_names(&self) -> Vec<String> {
        self.frames.iter().flat_map(|f| f.scopes.iter().flat_map(|s| s.keys().cloned())).collect()
    }

    pub(crate) fn unknown_name(&self, name: &str, pos: Pos, as_call: bool) -> AryanError {
        if name.starts_with("__p") || name == "_" {
            return ge("`_` only works inside a spell's arguments", pos)
                .hint("like `xs.map(_ * 2)` or `xs.filter(_ > 0)`");
        }
        let what = if as_call { "spell" } else { "name" };
        let e = ge(format!("unknown {what} `{name}`"), pos);
        if !as_call && self.gone.contains(name) {
            return e.hint(format!(
                "`{name}` was created inside a block (like an `if` or a loop), so it disappeared when the block ended.\ncreate it before the block, for example `{name} = 0` or `{name} = \"\"`, then change it inside"
            ));
        }
        if let Some(h) = habit(name) {
            return e.hint(h);
        }
        if self.pending.contains(name) {
            return ge(format!("aryan can't tell what `{name}` returns yet"), pos)
                .hint(format!("give `{name}` a return type, like `spell {name}(...) -> int => ...`"));
        }
        let hint = if as_call {
            did_you_mean(name, self.funcs.keys().map(|s| s.as_str()).chain(builtins::BUILTINS.iter().copied()))
        } else {
            let names = self.visible_names();
            did_you_mean(name, names.iter().map(|s| s.as_str()))
        };
        match hint {
            Some(h) => e.hint(h),
            None => e,
        }
    }

    // ---------- spells & statements ----------

    fn infer_ret(&mut self, f: &Func, params: &[Ty]) -> R<Ty> {
        let Some(Stmt::Yeet(Some(e), _)) = f.body.first() else { unreachable!() };
        self.begin_fn(Ty::Void);
        for (p, t) in f.params.iter().zip(params) {
            self.declare(&p.name, t.clone(), false);
        }
        self.inferring = true;
        let r = self.expr(e, None);
        self.inferring = false;
        let (_, t) = r?;
        if t == Ty::Nothing {
            return Err(ge(format!("aryan can't tell what `{}` returns", f.name), f.pos)
                .hint(format!("add a return type: `spell {}(...) -> ?int => ...`", f.name)));
        }
        Ok(t)
    }

    fn func(&mut self, f: &Func) -> R<()> {
        let sig = self.funcs[&f.name].clone();
        self.begin_fn(sig.ret.clone());
        let mut ps = vec![];
        let mut seen = HashSet::new();
        for (p, t) in f.params.iter().zip(&sig.params) {
            if !seen.insert(p.name.clone()) {
                return Err(ge(format!("two ingredients called `{}`", p.name), p.pos));
            }
            let cn = self.declare(&p.name, t.clone(), false);
            ps.push(format!("{} {cn}", t.c()));
        }
        let ps = if ps.is_empty() { "void".to_string() } else { ps.join(", ") };
        self.out += &format!("static {} g_{}({ps}) {{\n", sig.ret.c(), f.name);
        self.indent = 1;
        let returns_value = sig.ret != Ty::Void && !sig.ret.is_void_res();
        let n = f.body.len();
        let mut implicit = false;
        for (i, s) in f.body.iter().enumerate() {
            match s {
                // the last expression of a spell is its value
                Stmt::Expr(e) if i + 1 == n && returns_value => {
                    implicit = true;
                    self.stmt(&Stmt::Yeet(Some(e.clone()), e.pos))?
                }
                // `spell hi => shout("hi")` returns nothing
                Stmt::Yeet(Some(e), _) if f.arrow && sig.ret == Ty::Void => self.stmt(&Stmt::Expr(e.clone()))?,
                _ => self.stmt(s)?,
            }
        }
        if !implicit && !always_returns(&f.body) {
            match &sig.ret {
                Ty::Void => {}
                t if t.is_void_res() => self.line("return (res_void){.ok = true};"),
                t => {
                    return Err(ge(format!("spell `{}` might finish without a `{}` to give back", f.name, t.name()), f.pos)
                        .hint("end the spell with a value, or `yeet` on every path"))
                }
            }
        }
        self.out += "}\n\n";
        Ok(())
    }

    fn block(&mut self, b: &Block, binds: Vec<(String, Ty, String)>) -> R<()> {
        self.push_scope();
        self.indent += 1;
        for (name, ty, init) in binds {
            let cn = self.declare_view(&name, ty.clone());
            let ct = self.cty(&ty)?;
            self.line(&format!("{ct} {cn} = {init};"));
        }
        for s in b {
            self.stmt(s)?;
        }
        self.indent -= 1;
        self.pop_scope();
        Ok(())
    }

    fn loop_body(&mut self, b: &Block, binds: Vec<(String, Ty, String)>) -> R<()> {
        self.loop_depth += 1;
        let r = self.block(b, binds);
        self.loop_depth -= 1;
        r
    }

    fn stmt(&mut self, s: &Stmt) -> R<()> {
        match s {
            Stmt::Let { name, mutable, ty, value, .. } => {
                let (code, t) = match ty {
                    Some(te) => {
                        let t = self.resolve(te)?;
                        (self.expr_as(value, &t)?, t)
                    }
                    None => {
                        let (code, t) = self.expr(value, None)?;
                        if t == Ty::Nothing {
                            return Err(ge("can't tell what kind of `nothing` this is", value.pos)
                                .hint(format!("add a type: `summon {name}: ?int = nothing`")));
                        }
                        if t == Ty::Void {
                            return Err(ge("this doesn't produce a value to summon", value.pos));
                        }
                        (code, t)
                    }
                };
                let code = self.retain_if_place(code, &t, value)?;
                let ct = self.cty(&t)?;
                let cn = self.declare(name, t, *mutable);
                self.line(&format!("{ct} {cn} = {code};"));
            }
            // `x = 5` with no `x` yet simply creates it (changeable), like Python
            Stmt::Assign { target: Expr { kind: ExprKind::Var(n), .. }, op: None, value, pos }
                if self.lookup(n).is_none() && !self.funcs.contains_key(n) =>
            {
                return self.stmt(&Stmt::Let { name: n.clone(), mutable: true, ty: None, value: value.clone(), pos: *pos });
            }
            Stmt::Assign { target, op, value, pos } => {
                let (lv, ty, root, mutable) = self.lvalue(target)?;
                if !mutable {
                    return Err(ge(format!("`{root}` was made with `:=` or `summon`, so it can't change"), *pos)
                        .hint(format!("create it with `{root} = ...` instead, and then it can change")));
                }
                let ct = self.cty(&ty)?;
                match op {
                    None => {
                        let code = self.expr_as(value, &ty)?;
                        let code = self.retain_if_place(code, &ty, value)?;
                        let v = self.tmp();
                        self.line(&format!("{{ {ct} {v} = {code}; {lv} = {v}; }}"));
                    }
                    Some(op) => {
                        let (rc, rt) = self.expr(value, Some(&ty))?;
                        let (v, p) = (self.tmp(), self.tmp());
                        let rct = self.cty(&rt)?;
                        let (bc, bt) = self.binary_codes(*op, &format!("(*{p})"), &ty, &v, &rt, *pos)?;
                        let bc = self.coerce(bc, &bt, &ty, *pos)?;
                        self.line(&format!("{{ {rct} {v} = {rc}; {ct} *{p} = &({lv}); *{p} = {bc}; }}"));
                    }
                }
            }
            // a bare `say` on its own line prints an empty line
            Stmt::Expr(Expr { kind: ExprKind::Var(n), pos })
                if matches!(n.as_str(), "say" | "shout" | "print") && self.lookup(n).is_none() && !self.funcs.contains_key(n) =>
            {
                let call = Expr { kind: ExprKind::Call(n.clone(), vec![]), pos: *pos };
                return self.stmt(&Stmt::Expr(call));
            }
            Stmt::Expr(e) => {
                let (code, t) = self.expr(e, None)?;
                if let Ty::Res(_) = t {
                    return Err(ge(format!("this might fail (it's `{}`), but nobody handles the oops", t.name()), e.pos)
                        .hint("pass it up with `try ...`, or handle it with `peek _ = ... { } otherwise err { }`"));
                }
                self.line(&format!("{code};"));
            }
            Stmt::Yeet(v, pos) => {
                let ret = self.cur_ret.clone();
                match v {
                    None if ret == Ty::Void => self.line("return;"),
                    None if ret.is_void_res() => self.line("return (res_void){.ok = true};"),
                    None => return Err(ge(format!("`yeet` needs a value here - this spell gives back `{}`", ret.name()), *pos)),
                    Some(e) if ret.is_void_res() && self.expr(e, None)?.1.is_void_res() => {
                        let (code, _) = self.expr(e, None)?;
                        self.line(&format!("return {code};"));
                    }
                    Some(e) if ret == Ty::Void || ret.is_void_res() => {
                        return Err(ge("this spell doesn't give back a value, so `yeet` can't carry one", e.pos)
                            .hint("add a return type like `-> int`, or just write `yeet`"))
                    }
                    Some(e) => {
                        let code = self.expr_as(e, &ret)?;
                        // returning one of our own locals moves it; anything else is an extra owner
                        let own = matches!(&e.kind, ExprKind::Var(n) if self.lookup(n).is_some_and(|v| v.own_local));
                        let code = if own { code } else { self.retain_if_place(code, &ret, e)? };
                        self.line(&format!("return {code};"));
                    }
                }
            }
            Stmt::Oops(e, pos) => {
                let ret = self.cur_ret.clone();
                if !matches!(ret, Ty::Res(_)) {
                    let suggestion = if ret == Ty::Void { "!".to_string() } else { format!("!{}", ret.name()) };
                    return Err(ge("`oops` only works in spells that can fail", *pos)
                        .hint(format!("make the spell return `{suggestion}` so callers know it can fail")));
                }
                let msg = self.expr_as(e, &Ty::Str)?;
                let ct = self.cty(&ret)?;
                self.line(&format!("return ({ct}){{.ok = false, .err = {msg}}};"));
            }
            Stmt::If { cond, then, els } => {
                let c = self.expr_as(cond, &Ty::Bool)?;
                self.line(&format!("if ({c}) {{"));
                self.block(then, vec![])?;
                if let Some(els) = els {
                    self.line("} else {");
                    self.block(els, vec![])?;
                }
                self.line("}");
            }
            Stmt::While { cond, body } => {
                let c = self.expr_as(cond, &Ty::Bool)?;
                self.line(&format!("while ({c}) {{"));
                self.loop_body(body, vec![])?;
                self.line("}");
            }
            Stmt::For { var, var2, iter, body } => self.for_stmt(var, var2.as_deref(), iter, body)?,
            Stmt::Break(pos) | Stmt::Continue(pos) => {
                let (word, c) = if matches!(s, Stmt::Break(_)) { ("bail", "break;") } else { ("skip", "continue;") };
                if self.loop_depth == 0 {
                    return Err(ge(format!("`{word}` only works inside `spin` or `chant` loops"), *pos));
                }
                self.line(c);
            }
            Stmt::Peek { name, value, then, err_name, els, pos } => {
                let (code, t) = self.expr(value, None)?;
                let (inner, flag, is_res) = match &t {
                    Ty::Opt(i) => ((**i).clone(), "has", false),
                    Ty::Res(i) => ((**i).clone(), "ok", true),
                    _ => {
                        return Err(ge(format!("`peek` opens `?T` and `!T` values, but this is `{}`", t.name()), value.pos))
                    }
                };
                if inner == Ty::Void && name != "_" {
                    return Err(ge("there's no value inside a `!` to peek at", *pos)
                        .hint("write `peek _ = ...` to just check for success"));
                }
                let tmp = self.tmp();
                let ct = self.cty(&t)?;
                self.line("{");
                self.indent += 1;
                self.line(&format!("{ct} {tmp} = {code};"));
                self.line(&format!("if ({tmp}.{flag}) {{"));
                let binds = if name == "_" {
                    vec![]
                } else {
                    let v = self.retain(format!("{tmp}.val"), &inner)?;
                    vec![(name.clone(), inner, v)]
                };
                self.block(then, binds)?;
                if let Some(els) = els {
                    self.line("} else {");
                    let binds = match err_name {
                        Some(en) if en != "_" && is_res => vec![(en.clone(), Ty::Str, format!("{tmp}.err"))],
                        Some(en) if en != "_" => vec![(en.clone(), Ty::Str, c_lit("nothing"))],
                        _ => vec![],
                    };
                    self.block(els, binds)?;
                }
                self.line("}");
                self.indent -= 1;
                self.line("}");
            }
        }
        Ok(())
    }

    fn for_stmt(&mut self, var: &str, var2: Option<&str>, iter: &Expr, body: &Block) -> R<()> {
        // numeric ranges loop directly, without building a list
        if let ExprKind::Range(Some(a), Some(b), inclusive) = &iter.kind {
            if var2.is_some() {
                return Err(ge("a range only has one value per round: `chant i in 0..n`", iter.pos));
            }
            let s = self.expr_as(a, &Ty::Int)?;
            let e = self.expr_as(b, &Ty::Int)?;
            let (i, startv, endv, k, n) = (self.tmp(), self.tmp(), self.tmp(), self.tmp(), self.tmp());
            if *inclusive {
                // count with an unsigned counter so `..=` the largest int can't wrap forever
                self.line(&format!("{{ int64_t {startv} = {s}, {endv} = {e};"));
                self.line(&format!("for (uint64_t {k} = 0, {n} = {startv} <= {endv} ? (uint64_t){endv} - (uint64_t){startv} + 1 : 0; {k} < {n}; {k}++) {{"));
                self.line(&format!("    int64_t {i} = (int64_t)((uint64_t){startv} + {k});"));
                self.loop_body(body, vec![(var.into(), Ty::Int, i)])?;
                self.line("} }");
            } else {
                self.line(&format!("for (int64_t {i} = {s}, {endv} = {e}; {i} < {endv}; {i}++) {{"));
                self.loop_body(body, vec![(var.into(), Ty::Int, i)])?;
                self.line("}");
            }
            return Ok(());
        }
        let (code, t) = self.expr(iter, None)?;
        let (list_code, elem) = match &t {
            Ty::List(e) => (self.retain(code, &t)?, (**e).clone()),
            Ty::Str => (format!("ar_chars({code})"), Ty::Str),
            Ty::Map(k, v) => {
                let (k, v) = ((**k).clone(), (**v).clone());
                let (m, e) = (self.tmp(), self.tmp());
                let (kc, vc) = (self.cty(&k)?, self.cty(&v)?);
                let mc = self.retain(code, &t)?;
                self.line("{");
                self.line(&format!("    ar_map {m} = {mc};"));
                self.line(&format!("    for (int64_t {e} = 0; {m}.b && {e} < {m}.b->n; {e}++) {{"));
                self.line(&format!("        if (!{m}.b->alive[{e}]) continue;"));
                let mut binds = vec![(var.to_string(), k, format!("(({kc} *)(void *){m}.b->keys)[{e}]"))];
                if let Some(v2) = var2 {
                    binds.push((v2.to_string(), v, format!("*({vc} *)(void *)({m}.b->vals + {e} * sizeof({vc}))")));
                }
                self.indent += 1;
                self.loop_body(body, binds)?;
                self.indent -= 1;
                self.line("    }");
                self.line("}");
                return Ok(());
            }
            _ => {
                return Err(ge(format!("can't `chant` over a `{}`", t.name()), iter.pos)
                    .hint("chant over a range `0..n`, a list, a map or a string"))
            }
        };
        let (l, i) = (self.tmp(), self.tmp());
        let ec = self.cty(&elem)?;
        self.line("{");
        self.line(&format!("    ar_list {l} = {list_code};"));
        self.line(&format!("    for (int64_t {i} = 0; {i} < {l}.len; {i}++) {{"));
        let item = format!("AR_LDATA({l}, {ec})[{i}]");
        let binds = match var2 {
            Some(v2) => vec![(var.to_string(), Ty::Int, i.clone()), (v2.to_string(), elem, item)],
            None => vec![(var.to_string(), elem, item)],
        };
        self.indent += 1;
        self.loop_body(body, binds)?;
        self.indent -= 1;
        self.line("    }");
        self.line("}");
        Ok(())
    }

    /// Something assignable: a variable, or a field/index path rooted at one.
    /// Returns (C lvalue, type, root variable name, is the root mutable).
    pub(crate) fn lvalue(&mut self, e: &Expr) -> R<(String, Ty, String, bool)> {
        match &e.kind {
            ExprKind::Var(n) => match self.lookup(n) {
                Some(v) => Ok((v.cname, v.ty, n.clone(), v.mutable)),
                None => Err(self.unknown_name(n, e.pos, false)),
            },
            ExprKind::Field(base, f) => {
                let (lv, bt, root, m) = self.lvalue(base)?;
                let fty = self.field_type(&bt, f, e.pos)?;
                Ok((format!("{lv}.f_{f}"), fty, root, m))
            }
            ExprKind::Index(base, idx) => {
                let (lv, bt, root, m) = self.lvalue(base)?;
                match &bt {
                    Ty::List(t) => {
                        let t = (**t).clone();
                        let i = self.expr_as(idx, &Ty::Int)?;
                        let (tc, er) = (self.cty(&t)?, self.eret(&t)?);
                        Ok((format!("(*({tc} *)ar_list_mut(&({lv}), {i}, sizeof({tc}), {er}, {}))", e.pos.line), t, root, m))
                    }
                    Ty::Map(k, v) => {
                        let (k, v) = ((**k).clone(), (**v).clone());
                        let key = self.expr_as(idx, &k)?;
                        let (kc, vc, md, kt) = (self.cty(&k)?, self.cty(&v)?, self.mapdesc(&k, &v)?, self.tmp());
                        Ok((format!("(*({{ {kc} {kt} = {key}; ({vc} *)ar_map_slot(&({lv}), &{kt}, {md}); }}))"), v, root, m))
                    }
                    Ty::Str => Err(ge("strings can't change in place", e.pos)
                        .hint("build a new one instead, like `s = s[0..2] + \"!\"`")),
                    t => Err(ge(format!("can't index into a `{}`", t.name()), e.pos)),
                }
            }
            _ => Err(ge("can't assign to this", e.pos)
                .hint("you can assign to names, fields and indexes, like `x = 1`, `p.x = 1`, `xs[0] = 1`")),
        }
    }

    pub(crate) fn field_type(&self, t: &Ty, f: &str, pos: Pos) -> R<Ty> {
        let Ty::Struct(sn) = t else {
            let e = ge(format!("`{}` values don't have a field `{f}`", t.name()), pos);
            return Err(match t {
                Ty::Opt(_) => e.hint("it might be `nothing` - open it with `peek` or `??` first"),
                Ty::Res(_) => e.hint("it might have failed - open it with `try`, `peek` or `??` first"),
                _ => e,
            });
        };
        let info = &self.structs[sn];
        match info.fields.iter().find(|(n, _)| n == f) {
            Some((_, ft)) => Ok(ft.clone()),
            None => {
                let names: Vec<String> = info.fields.iter().map(|(n, _)| format!("`{n}`")).collect();
                Err(ge(format!("critter `{sn}` has no field `{f}`"), pos)
                    .hint(format!("it has: {}", if names.is_empty() { "no fields".into() } else { names.join(", ") })))
            }
        }
    }
}
