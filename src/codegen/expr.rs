//! Expressions: literals, names, calls, operators (incl. vectorized math), lambdas, indexing.

use super::*;

/// Does this expression read an existing value (as opposed to building a fresh one)?
/// Copies of existing values must "retain" their buffers for copy-on-write.
pub(crate) fn is_place(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Var(_)
        | ExprKind::Field(..)
        | ExprKind::Index(..)
        | ExprKind::Default(..)
        | ExprKind::Try(_)
        | ExprKind::Ternary(..) => true,
        ExprKind::Call(n, _) | ExprKind::Method(_, n, _) => matches!(
            n.as_str(),
            "get" | "first" | "last" | "pop" | "fr" | "max" | "min" | "goat" | "flop" | "find" | "nest" | "reduce" | "fold"
        ),
        _ => false,
    }
}

/// The common type of the two branches of `?:` (and similar), if there is one.
fn unify(a: &Ty, b: &Ty) -> Option<Ty> {
    if a == b {
        return Some(a.clone());
    }
    Some(match (a, b) {
        (Ty::Nothing, Ty::Opt(_)) => b.clone(),
        (Ty::Opt(_), Ty::Nothing) => a.clone(),
        (Ty::Nothing, x) | (x, Ty::Nothing) => Ty::opt(x.clone()),
        (Ty::Opt(i), x) if **i == *x => a.clone(),
        (x, Ty::Opt(i)) if **i == *x => b.clone(),
        _ => return None,
    })
}

impl Compiler {
    pub(crate) fn expr_as(&mut self, e: &Expr, want: &Ty) -> R<String> {
        let (code, t) = self.expr(e, Some(want))?;
        self.coerce(code, &t, want, e.pos)
    }

    /// Check that a value of type `from` can be used where `to` is expected,
    /// wrapping it into `?T` / `!T` automatically when needed.
    pub(crate) fn coerce(&mut self, code: String, from: &Ty, to: &Ty, pos: Pos) -> R<String> {
        if from == to && *from != Ty::Nothing {
            return Ok(code);
        }
        match (from, to) {
            (Ty::Nothing, Ty::Opt(_)) => Ok(format!("(({}){{.has = false}})", self.cty(to)?)),
            (f, Ty::Opt(inner)) if **inner == *f => Ok(format!("(({}){{.has = true, .val = {code}}})", self.cty(to)?)),
            (f, Ty::Res(inner)) if **inner == *f => Ok(format!("(({}){{.ok = true, .val = {code}}})", self.cty(to)?)),
            _ => {
                let msg = if *from == Ty::Void {
                    format!("expected `{}`, but this doesn't produce a value", to.name())
                } else {
                    format!("expected `{}`, but this is `{}`", to.name(), from.name())
                };
                let hint = match (from, to) {
                    (Ty::Opt(i), t) if **i == *t => Some("this might be `nothing` - unwrap it with `?? fallback` or `peek`".to_string()),
                    (Ty::Res(i), t) if **i == *t => Some("this might fail - handle it with `try`, `?? fallback` or `peek`".into()),
                    (Ty::Int, Ty::Float) => Some("convert it with `to_float(x)`".into()),
                    (Ty::Float, Ty::Int) => Some("convert it with `to_int(x)`, `round(x)`, `floor(x)` or `ceil(x)`".into()),
                    (Ty::Nothing, _) => Some("only `?T` types can be `nothing`".into()),
                    (_, Ty::Str) => Some("turn it into text with `str(x)` or \"{x}\"".into()),
                    (Ty::List(_), t) if !matches!(t, Ty::List(_)) => Some("this is a whole list - did you mean an element, like `xs[0]` or `first(xs)`?".into()),
                    _ => None,
                };
                let e = ge(msg, pos);
                Err(match hint {
                    Some(h) => e.hint(h),
                    None => e,
                })
            }
        }
    }

    pub(crate) fn expr(&mut self, e: &Expr, want: Option<&Ty>) -> R<(String, Ty)> {
        let pos = e.pos;
        Ok(match &e.kind {
            ExprKind::Int(n) => (format!("INT64_C({n})"), Ty::Int),
            ExprKind::Float(f) => (format!("{f:?}"), Ty::Float),
            ExprKind::Bool(b) => (b.to_string(), Ty::Bool),
            ExprKind::Nothing => match want {
                Some(t @ Ty::Opt(_)) => (format!("(({}){{.has = false}})", self.cty(t)?), t.clone()),
                _ => ("0".into(), Ty::Nothing),
            },
            ExprKind::Str(parts) => (self.interp(parts)?, Ty::Str),
            ExprKind::Var(n) => {
                if let Some(v) = self.lookup(n) {
                    (v.cname, v.ty)
                } else if self.funcs.contains_key(n)
                    || (builtins::BUILTINS.contains(&n.as_str()) && matches!(want, Some(Ty::Fn(..))))
                {
                    let (ps, ret) = match want {
                        Some(Ty::Fn(ps, r)) => (ps.clone(), Some((**r).clone())),
                        _ => {
                            let sig = self.funcs[n].clone();
                            (sig.params, Some(sig.ret))
                        }
                    };
                    self.named_as_lambda(n, &ps, ret.as_ref(), pos)?
                } else {
                    return Err(self.unknown_name(n, pos, false));
                }
            }
            ExprKind::Call(name, args) => self.call(name, args, pos, want)?,
            ExprKind::Method(recv, name, args) => {
                let mut all = vec![(**recv).clone()];
                all.extend(args.iter().cloned());
                self.call(name, &all, pos, want)?
            }
            ExprKind::Field(base, f) => {
                let (bc, bt) = self.expr(base, None)?;
                if let Ty::Struct(sn) = &bt {
                    if self.structs[sn].fields.iter().any(|(n, _)| n == f) {
                        let ft = self.field_type(&bt, f, pos)?;
                        return Ok((format!("({bc}).f_{f}"), ft));
                    }
                }
                // `xs.sum` == `xs.sum()`
                if self.funcs.contains_key(f) || builtins::BUILTINS.contains(&f.as_str()) {
                    return self.call(f, &[(**base).clone()], pos, want);
                }
                return Err(self.field_type(&bt, f, pos).unwrap_err());
            }
            ExprKind::StructLit(name, fields) => {
                let Some(info) = self.structs.get(name).cloned() else {
                    let e = ge(format!("unknown critter `{name}`"), pos);
                    return Err(match did_you_mean(name, self.structs.keys().map(|s| s.as_str())) {
                        Some(h) => e.hint(h),
                        None => e,
                    });
                };
                let mut seen = HashSet::new();
                let mut inits = vec![];
                for (fname, fexpr, fpos) in fields {
                    if !seen.insert(fname.clone()) {
                        return Err(ge(format!("field `{fname}` is given twice"), *fpos));
                    }
                    let fty = self.field_type(&Ty::Struct(name.clone()), fname, *fpos)?;
                    let code = self.expr_as(fexpr, &fty)?;
                    let code = self.retain_if_place(code, &fty, fexpr)?;
                    // fields are evaluated in the order they are written, on every C compiler
                    let v = self.tmp();
                    let fc = self.cty(&fty)?;
                    inits.push((format!("{fc} {v} = {code};"), format!(".f_{fname} = {v}")));
                }
                let missing: Vec<String> =
                    info.fields.iter().filter(|(n, _)| !seen.contains(n)).map(|(n, _)| format!("`{n}`")).collect();
                if !missing.is_empty() {
                    return Err(ge(format!("critter `{name}` is missing {}", missing.join(", ")), pos)
                        .hint("aryan has no null, so every field needs a value (use a `?T` field for \"maybe\")"));
                }
                let decls: String = inits.iter().map(|(d, _)| format!(" {d}")).collect();
                let sets: Vec<String> = inits.into_iter().map(|(_, s)| s).collect();
                (format!("({{{decls} (S_{name}){{{}}}; }})", sets.join(", ")), Ty::Struct(name.clone()))
            }
            ExprKind::List(items) => self.list_lit(items, want, pos)?,
            ExprKind::MapLit(pairs) => self.map_lit(pairs, want, pos)?,
            ExprKind::Index(base, idx) => self.index(base, idx, pos)?,
            ExprKind::Range(a, b, inclusive) => {
                let (Some(a), Some(b)) = (a, b) else {
                    return Err(ge("open-ended ranges only work inside `[...]`, like `xs[2..]`", pos));
                };
                let ac = self.expr_as(a, &Ty::Int)?;
                let bc = self.expr_as(b, &Ty::Int)?;
                if *inclusive {
                    (format!("ar_range_incl({ac}, {bc}, {})", pos.line), Ty::list(Ty::Int))
                } else {
                    (format!("ar_range({ac}, {bc}, 1, {})", pos.line), Ty::list(Ty::Int))
                }
            }
            ExprKind::Lambda(params, body) => match want {
                Some(Ty::Fn(ps, r)) => {
                    let (ps, r) = (ps.clone(), (**r).clone());
                    self.lambda(params, body, Some(&ps), Some(&r), pos)?
                }
                _ => self.lambda(params, body, None, None, pos)?,
            },
            ExprKind::Unary(op, x) => {
                let (c, t) = self.expr(x, None)?;
                self.unary_codes(*op, c, &t, x.pos)?
            }
            ExprKind::Binary(op, l, r) => self.binary(*op, l, r, pos)?,
            ExprKind::Ternary(c, a, b) => {
                let cc = self.expr_as(c, &Ty::Bool)?;
                let (ac, at) = self.expr(a, want)?;
                let bwant = if at == Ty::Nothing { want.cloned() } else { Some(at.clone()) };
                let (bc, bt) = self.expr(b, bwant.as_ref())?;
                let t = match (unify(&at, &bt), want) {
                    (Some(t), _) => t,
                    (None, Some(w)) => w.clone(),
                    (None, None) => {
                        return Err(ge(format!("the two sides of `?:` don't match: `{}` vs `{}`", at.name(), bt.name()), pos))
                    }
                };
                let ac = self.coerce(ac, &at, &t, a.pos)?;
                let bc = self.coerce(bc, &bt, &t, b.pos)?;
                (format!("({cc} ? {ac} : {bc})"), t)
            }
            ExprKind::Try(x) => self.try_expr(x, pos)?,
            ExprKind::Default(l, r) => {
                let (lc, lt) = self.expr(l, None)?;
                let (inner, flag) = match &lt {
                    Ty::Opt(i) => ((**i).clone(), "has"),
                    Ty::Res(i) if **i != Ty::Void => ((**i).clone(), "ok"),
                    _ => {
                        return Err(ge(format!("`??` needs a `?T` or `!T` on the left, but this is `{}`", lt.name()), l.pos))
                    }
                };
                let rc = self.expr_as(r, &inner)?;
                let tmp = self.tmp();
                let tc = self.cty(&lt)?;
                (format!("({{ {tc} {tmp} = {lc}; {tmp}.{flag} ? {tmp}.val : ({rc}); }})"), inner)
            }
        })
    }

    fn try_expr(&mut self, x: &Expr, pos: Pos) -> R<(String, Ty)> {
        if self.lambda_depth > 0 {
            return Err(ge("`try` can't be used inside a lambda", pos)
                .hint("unwrap with `?? fallback` instead, or use a named spell"));
        }
        if self.inferring {
            return Err(ge("aryan can't guess the return type of a `=>` spell that uses `try`", pos)
                .hint("add one, like `spell f(s: str) -> !int => ...`"));
        }
        let (c, t) = self.expr(x, None)?;
        let ret = self.cur_ret.clone();
        let tmp = self.tmp();
        Ok(match (&t, &ret) {
            (Ty::Res(inner), Ty::Res(_)) => {
                let (tc, rc) = (self.cty(&t)?, self.cty(&ret)?);
                let tail = if **inner == Ty::Void { String::new() } else { format!(" {tmp}.val;") };
                (
                    format!("({{ {tc} {tmp} = {c}; if (!{tmp}.ok) return ({rc}){{.ok = false, .err = {tmp}.err}};{tail} }})"),
                    (**inner).clone(),
                )
            }
            (Ty::Opt(inner), Ty::Opt(_)) => {
                let (tc, rc) = (self.cty(&t)?, self.cty(&ret)?);
                (
                    format!("({{ {tc} {tmp} = {c}; if (!{tmp}.has) return ({rc}){{.has = false}}; {tmp}.val; }})"),
                    (**inner).clone(),
                )
            }
            (Ty::Opt(inner), Ty::Res(_)) => {
                // a missing value inside a spell that can fail becomes an oops
                let (tc, rc) = (self.cty(&t)?, self.cty(&ret)?);
                let msg = c_lit(&format!("line {}: got `nothing`", pos.line));
                (
                    format!("({{ {tc} {tmp} = {c}; if (!{tmp}.has) return ({rc}){{.ok = false, .err = {msg}}}; {tmp}.val; }})"),
                    (**inner).clone(),
                )
            }
            (Ty::Res(_), _) | (Ty::Opt(_), _) => {
                let (kind, sugg) = if matches!(t, Ty::Res(_)) {
                    ("an oops", if ret == Ty::Void { "!".into() } else { format!("!{}", ret.name()) })
                } else {
                    ("a `nothing`", format!("?{}", ret.name()))
                };
                let e = ge(format!("`try` passes {kind} up to the caller, but this spell gives back `{}`", ret.name()), pos);
                return Err(if ret == Ty::Void && matches!(t, Ty::Opt(_)) {
                    e.hint("make the spell return `!`, or handle it here with `??` or `peek`")
                } else {
                    e.hint(format!("make the spell return `{sugg}`, or handle it here with `??` or `peek`"))
                });
            }
            _ => return Err(ge(format!("`try` only works on `?T` or `!T` values, this is `{}`", t.name()), pos)),
        })
    }

    fn list_lit(&mut self, items: &[Expr], want: Option<&Ty>, pos: Pos) -> R<(String, Ty)> {
        let mut elem = match want {
            Some(Ty::List(t)) => Some((**t).clone()),
            _ => None,
        };
        if items.is_empty() {
            return match elem {
                Some(t) => Ok(("((ar_list){0})".into(), Ty::list(t))),
                None => Err(ge("can't tell what kind of list `[]` is", pos).hint("add a type: `brew xs: [int] = []`")),
            };
        }
        let mut codes = vec![];
        for it in items {
            let (c, t) = self.expr(it, elem.as_ref())?;
            let et = match &elem {
                Some(et) => et.clone(),
                None => {
                    if t == Ty::Nothing || t == Ty::Void {
                        return Err(ge("can't tell what kind of list this is", it.pos).hint("add a type, like `xs: [?int] = [nothing, 1]`"));
                    }
                    elem = Some(t.clone());
                    t.clone()
                }
            };
            let c = self.coerce(c, &t, &et, it.pos)?;
            codes.push(self.retain_if_place(c, &et, it)?);
        }
        let et = elem.unwrap();
        let ec = self.cty(&et)?;
        let (l, d) = (self.tmp(), self.tmp());
        let mut s = format!("({{ ar_list {l} = ar_list_alloc({}, sizeof({ec})); {ec} *{d} = AR_LDATA({l}, {ec});", codes.len());
        for (i, c) in codes.iter().enumerate() {
            s += &format!(" {d}[{i}] = {c};");
        }
        s += &format!(" {l}.len = {}; {l}; }})", codes.len());
        Ok((s, Ty::list(et)))
    }

    fn map_lit(&mut self, pairs: &[(Expr, Expr)], want: Option<&Ty>, pos: Pos) -> R<(String, Ty)> {
        let (mut kt, mut vt) = match want {
            Some(Ty::Map(k, v)) => (Some((**k).clone()), Some((**v).clone())),
            _ => (None, None),
        };
        if pairs.is_empty() {
            return match (kt, vt) {
                (Some(k), Some(v)) => Ok(("((ar_map){0})".into(), Ty::map(k, v))),
                _ => Err(ge("can't tell what kind of map `{}` is", pos).hint("add a type: `brew m: {str: int} = {}`")),
            };
        }
        let mut sets = vec![];
        for (k, v) in pairs {
            let (kc, ktt) = self.expr(k, kt.as_ref())?;
            let k_ty = kt.clone().unwrap_or_else(|| ktt.clone());
            if !k_ty.is_map_key() {
                return Err(ge(format!("map keys must be `int` or `str`, not `{}`", k_ty.name()), k.pos));
            }
            let kc = self.coerce(kc, &ktt, &k_ty, k.pos)?;
            kt = Some(k_ty);
            let (vc, vtt) = self.expr(v, vt.as_ref())?;
            if vt.is_none() && (vtt == Ty::Nothing || vtt == Ty::Void) {
                return Err(ge("can't tell what kind of map this is", v.pos).hint("add a type, like `m: {str: ?int} = ...`"));
            }
            let v_ty = vt.clone().unwrap_or_else(|| vtt.clone());
            let vc = self.coerce(vc, &vtt, &v_ty, v.pos)?;
            let vc = self.retain_if_place(vc, &v_ty, v)?;
            vt = Some(v_ty);
            sets.push((kc, vc));
        }
        let (k, v) = (kt.unwrap(), vt.unwrap());
        let (kc, vc, md) = (self.cty(&k)?, self.cty(&v)?, self.mapdesc(&k, &v)?);
        let m = self.tmp();
        let mut s = format!("({{ ar_map {m} = {{0}};");
        for (kcode, vcode) in sets {
            let (kv, vv) = (self.tmp(), self.tmp());
            s += &format!(" {{ {vc} {vv} = {vcode}; {kc} {kv} = {kcode}; *({vc} *)ar_map_slot(&{m}, &{kv}, {md}) = {vv}; }}");
        }
        s += &format!(" {m}; }})");
        Ok((s, Ty::map(k, v)))
    }

    fn index(&mut self, base: &Expr, idx: &Expr, pos: Pos) -> R<(String, Ty)> {
        let line = pos.line;
        let (bc, bt) = self.expr(base, None)?;
        if let ExprKind::Range(a, b, inclusive) = &idx.kind {
            let (ha, ac) = match a {
                Some(a) => ("true", self.expr_as(a, &Ty::Int)?),
                None => ("false", "0".to_string()),
            };
            let (hb, ec) = match b {
                Some(b) => {
                    let c = self.expr_as(b, &Ty::Int)?;
                    // `..=` end + 1, saturating so `xs[a..=MAX]` can't wrap around
                    ("true", if *inclusive { format!("({{ int64_t _e = {c}; _e == INT64_MAX ? _e : _e + 1; }})") } else { c })
                }
                None => ("false", "0".to_string()),
            };
            return Ok(match &bt {
                Ty::List(t) => {
                    let (tc, er) = (self.cty(t)?, self.eret(t)?);
                    (format!("ar_list_slice({bc}, {ha}, {ac}, {hb}, {ec}, sizeof({tc}), {er})"), bt.clone())
                }
                Ty::Str => (format!("ar_str_slice({bc}, {ha}, {ac}, {hb}, {ec})"), Ty::Str),
                _ => return Err(ge(format!("can't slice a `{}`", bt.name()), pos)),
            });
        }
        Ok(match &bt {
            Ty::List(t) => {
                let t = (**t).clone();
                let (ic, it) = self.expr(idx, None)?;
                let tc = self.cty(&t)?;
                match &it {
                    Ty::Int => (format!("(*({tc} *)ar_list_at({bc}, {ic}, sizeof({tc}), {line}))"), t),
                    Ty::List(b) if **b == Ty::Bool => {
                        let er = self.eret(&t)?;
                        (format!("ar_list_mask({bc}, {ic}, sizeof({tc}), {er}, {line})"), bt.clone())
                    }
                    _ => {
                        return Err(ge(format!("list indexes must be `int` (or a `[bool]` mask), not `{}`", it.name()), idx.pos))
                    }
                }
            }
            Ty::Str => {
                let ic = self.expr_as(idx, &Ty::Int)?;
                (format!("ar_str_at({bc}, {ic}, {line})"), Ty::Str)
            }
            Ty::Map(k, v) => {
                let (k, v) = ((**k).clone(), (**v).clone());
                let key = self.expr_as(idx, &k)?;
                let ot = Ty::opt(v.clone());
                let (kc, vc, oc, md) = (self.cty(&k)?, self.cty(&v)?, self.cty(&ot)?, self.mapdesc(&k, &v)?);
                let (kt, p) = (self.tmp(), self.tmp());
                (
                    format!("({{ {kc} {kt} = {key}; {vc} *{p} = ({vc} *)ar_map_get({bc}, &{kt}, {md}); {p} ? ({oc}){{.has = true, .val = *{p}}} : ({oc}){{.has = false}}; }})"),
                    ot,
                )
            }
            _ => return Err(ge(format!("can't index into a `{}`", bt.name()), pos)),
        })
    }

    /// Generates `({ out = new list; for each x in src: out[i] = body(x) })`.
    /// `x` must be the variable name used inside `body`.
    pub(crate) fn map_list(&mut self, src: &str, et: &Ty, rt: &Ty, x: &str, body: &str) -> R<String> {
        let (s, o, i) = (self.tmp(), self.tmp(), self.tmp());
        let (ec, rc) = (self.cty(et)?, self.cty(rt)?);
        Ok(format!(
            "({{ ar_list {s} = {src}; ar_list {o} = ar_list_alloc({s}.len, sizeof({rc})); for (int64_t {i} = 0; {i} < {s}.len; {i}++) {{ {ec} {x} = AR_LDATA({s}, {ec})[{i}]; AR_LDATA({o}, {rc})[{i}] = {body}; }} {o}.len = {s}.len; {o}; }})"
        ))
    }

    fn unary_codes(&mut self, op: UnOp, c: String, t: &Ty, pos: Pos) -> R<(String, Ty)> {
        Ok(match (op, t) {
            (UnOp::Neg, Ty::Int | Ty::Float) => (format!("(-{c})"), t.clone()),
            (UnOp::Not, Ty::Bool) => (format!("(!{c})"), Ty::Bool),
            (_, Ty::List(et)) => {
                let x = self.tmp();
                let (bc, bt) = self.unary_codes(op, x.clone(), et, pos)?;
                (self.map_list(&c, et, &bt, &x, &bc)?, Ty::list(bt))
            }
            (UnOp::Neg, _) => return Err(ge(format!("can't negate a `{}`", t.name()), pos)),
            (UnOp::Not, _) => (format!("(!{})", self.coerce(c, t, &Ty::Bool, pos)?), Ty::Bool),
        })
    }

    fn binary(&mut self, op: BinOp, l: &Expr, r: &Expr, pos: Pos) -> R<(String, Ty)> {
        use BinOp::*;
        let (lc, lt) = self.expr(l, None)?;
        let rwant = if op == Concat { Some(lt.clone()) } else { None };
        let (rc, rt) = self.expr(r, rwant.as_ref())?;
        match op {
            In => self.membership(lc, &lt, rc, &rt, pos),
            Concat => match (&lt, &rt) {
                (Ty::List(a), Ty::List(b)) if a == b => {
                    let (ec, er) = (self.cty(a)?, self.eret(a)?);
                    Ok((format!("ar_list_concat({lc}, {rc}, sizeof({ec}), {er})"), lt.clone()))
                }
                (Ty::Str, Ty::Str) => Ok((format!("ar_concat({lc}, {rc})"), Ty::Str)),
                _ => Err(ge(format!("`++` glues two lists (or strings) together, not `{}` and `{}`", lt.name(), rt.name()), pos)
                    .hint("to add one item, use `xs ++ [x]` or `xs.push(x)`")),
            },
            And | Or => self.binary_codes(op, &lc, &lt, &rc, &rt, pos),
            _ => {
                // evaluate the left side first on every C compiler
                let (a, b) = (self.tmp(), self.tmp());
                let (ac, bc) = (self.cty(&lt)?, self.cty(&rt)?);
                let (code, t) = self.binary_codes(op, &a, &lt, &b, &rt, pos)?;
                Ok((format!("({{ {ac} {a} = {lc}; {bc} {b} = {rc}; {code}; }})"), t))
            }
        }
    }

    fn membership(&mut self, lc: String, lt: &Ty, rc: String, rt: &Ty, pos: Pos) -> R<(String, Ty)> {
        let v = self.tmp();
        Ok(match rt {
            Ty::List(e) if **e == *lt && lt.kind().is_some() => {
                let ec = self.cty(lt)?;
                (format!("({{ {ec} {v} = {lc}; ar_index_of({rc}, &{v}, {}) >= 0; }})", lt.kind().unwrap()), Ty::Bool)
            }
            Ty::Map(k, val) if **k == *lt => {
                let (kc, md) = (self.cty(k)?, self.mapdesc(k, val)?);
                (format!("({{ {kc} {v} = {lc}; ar_map_get({rc}, &{v}, {md}) != NULL; }})"), Ty::Bool)
            }
            Ty::Str if *lt == Ty::Str => (format!("ar_contains_str({rc}, {lc})"), Ty::Bool),
            _ => return Err(ge(format!("can't check if a `{}` is `in` a `{}`", lt.name(), rt.name()), pos)),
        })
    }

    /// Operator on already-compiled operands. Lists are handled element-wise
    /// (NumPy/APL style): `xs * 2`, `xs + ys`, `xs > 3` -> `[bool]`.
    pub(crate) fn binary_codes(&mut self, op: BinOp, lc: &str, lt: &Ty, rc: &str, rt: &Ty, pos: Pos) -> R<(String, Ty)> {
        use BinOp::*;
        let line = pos.line;
        if matches!(lt, Ty::List(_)) || matches!(rt, Ty::List(_)) {
            let (ea, l_list) = match lt {
                Ty::List(e) => ((**e).clone(), true),
                t => (t.clone(), false),
            };
            let (eb, r_list) = match rt {
                Ty::List(e) => ((**e).clone(), true),
                t => (t.clone(), false),
            };
            let (xa, xb) = (self.tmp(), self.tmp());
            let (ec, et) = self.binary_codes(op, &xa, &ea, &xb, &eb, pos)?;
            let (la, lb, o, i, n) = (self.tmp(), self.tmp(), self.tmp(), self.tmp(), self.tmp());
            let (ltc, rtc, eac, ebc, etc) = (self.cty(lt)?, self.cty(rt)?, self.cty(&ea)?, self.cty(&eb)?, self.cty(&et)?);
            let ae = if l_list { format!("AR_LDATA({la}, {eac})[{i}]") } else { la.clone() };
            let be = if r_list { format!("AR_LDATA({lb}, {ebc})[{i}]") } else { lb.clone() };
            let len = if l_list { format!("{la}.len") } else { format!("{lb}.len") };
            let check = if l_list && r_list { format!("ar_same_len({la}.len, {lb}.len, {line});") } else { String::new() };
            return Ok((
                format!("({{ {ltc} {la} = {lc}; {rtc} {lb} = {rc}; {check} int64_t {n} = {len}; ar_list {o} = ar_list_alloc({n}, sizeof({etc})); for (int64_t {i} = 0; {i} < {n}; {i}++) {{ {eac} {xa} = {ae}; {ebc} {xb} = {be}; AR_LDATA({o}, {etc})[{i}] = {ec}; }} {o}.len = {n}; {o}; }})"),
                Ty::list(et),
            ));
        }
        let s = op.symbol();
        let ok = match (op, lt, rt) {
            (Add | Sub | Mul, Ty::Int, Ty::Int) | (Add | Sub | Mul | Div, Ty::Float, Ty::Float) => {
                Some((format!("({lc} {s} {rc})"), lt.clone()))
            }
            (Div, Ty::Int, Ty::Int) => Some((format!("ar_div({lc}, {rc}, {line})"), Ty::Int)),
            (Mod, Ty::Int, Ty::Int) => Some((format!("ar_mod({lc}, {rc}, {line})"), Ty::Int)),
            (Mod, Ty::Float, Ty::Float) => Some((format!("fmod({lc}, {rc})"), Ty::Float)),
            (Pow, Ty::Int, Ty::Int) => Some((format!("ar_ipow({lc}, {rc}, {line})"), Ty::Int)),
            (Pow, Ty::Float, Ty::Float) => Some((format!("pow({lc}, {rc})"), Ty::Float)),
            (Pow, Ty::Float, Ty::Int) => Some((format!("pow({lc}, (double)({rc}))"), Ty::Float)),
            (Add, Ty::Str, Ty::Str) => Some((format!("ar_concat({lc}, {rc})"), Ty::Str)),
            (Eq | Ne | Lt | Le | Gt | Ge, Ty::Int, Ty::Int) | (Eq | Ne | Lt | Le | Gt | Ge, Ty::Float, Ty::Float) => {
                Some((format!("({lc} {s} {rc})"), Ty::Bool))
            }
            (Eq | Ne, Ty::Bool, Ty::Bool) => Some((format!("({lc} {s} {rc})"), Ty::Bool)),
            (Eq | Ne | Lt | Le | Gt | Ge, Ty::Str, Ty::Str) => {
                Some((format!("(ar_str_cmp({lc}, {rc}) {s} 0)"), Ty::Bool))
            }
            (And, Ty::Bool, Ty::Bool) => Some((format!("({lc} && {rc})"), Ty::Bool)),
            (Or, Ty::Bool, Ty::Bool) => Some((format!("({lc} || {rc})"), Ty::Bool)),
            _ => None,
        };
        ok.ok_or_else(|| {
            let e = ge(format!("can't `{s}` a `{}` and a `{}`", lt.name(), rt.name()), pos);
            match (lt, rt) {
                (Ty::Int, Ty::Float) | (Ty::Float, Ty::Int) => {
                    e.hint("aryan will never mix ints and floats secretly - use `to_float(x)` or `to_int(x)`")
                }
                (Ty::Str, _) | (_, Ty::Str) if op == Add => e.hint("to glue text together, try \"{a}{b}\""),
                (Ty::Opt(_), _) | (_, Ty::Opt(_)) => e.hint("one side might be `nothing` - unwrap it with `??` or `peek` first"),
                (Ty::Res(_), _) | (_, Ty::Res(_)) => e.hint("one side might have failed - unwrap it with `try`, `??` or `peek` first"),
                _ => e,
            }
        })
    }

    // ---------- lambdas & spell values ----------

    pub(crate) fn lambda(
        &mut self,
        params: &[Param],
        body: &Expr,
        want_ps: Option<&[Ty]>,
        want_ret: Option<&Ty>,
        pos: Pos,
    ) -> R<(String, Ty)> {
        // `xs.map(_ * _)` squares: with one value expected, every `_` means that one value
        let collapse = want_ps.is_some_and(|wp| wp.len() == 1)
            && params.len() > 1
            && params.iter().all(|p| p.name.starts_with("__p") && p.ty.is_none());
        let all_params = params;
        let params = if collapse { &all_params[..1] } else { all_params };
        if let Some(wp) = want_ps {
            if wp.len() != params.len() {
                return Err(ge(
                    format!("this lambda takes {} ingredient(s), but {} are expected here", params.len(), wp.len()),
                    pos,
                ));
            }
        }
        let mut ptys = vec![];
        for (i, p) in params.iter().enumerate() {
            let t = match (&p.ty, want_ps) {
                (Some(te), Some(wp)) => {
                    let t = self.resolve(te)?;
                    if t != wp[i] {
                        return Err(ge(format!("`{}` is annotated as `{}`, but here it will be given a `{}`", p.name, t.name(), wp[i].name()), p.pos)
                            .hint(format!("change the annotation to `{}: {}`, or leave it off", p.name, wp[i].name())));
                    }
                    t
                }
                (Some(te), None) => self.resolve(te)?,
                (None, Some(wp)) => wp[i].clone(),
                (None, None) => {
                    let shown = if p.name.starts_with("__p") { "_".to_string() } else { p.name.clone() };
                    return Err(ge(format!("can't tell the type of `{shown}` here"), p.pos)
                        .hint("annotate the lambda, like `|x: int| x * 2`"));
                }
            };
            ptys.push(t);
        }
        self.counter += 1;
        let id = self.counter;
        self.frames.push(Frame { scopes: vec![HashMap::new()], captures: vec![] });
        self.lambda_depth += 1;
        let mut pdecl = vec!["void *_envp".to_string()];
        for (p, t) in params.iter().zip(&ptys) {
            let cn = self.declare(&p.name, t.clone(), false);
            pdecl.push(format!("{} {cn}", self.cty(t)?));
            if collapse {
                for extra in &all_params[1..] {
                    self.alias_local(&extra.name, &cn, t.clone());
                }
            }
        }
        let (bc, bt) = self.expr(body, want_ret.filter(|t| **t != Ty::Void))?;
        let (bc, rt) = match want_ret {
            Some(Ty::Void) => (bc, Ty::Void),
            Some(r) => (self.coerce(bc, &bt, r, body.pos)?, r.clone()),
            None => {
                if bt == Ty::Nothing {
                    return Err(ge("can't tell what this lambda gives back", body.pos));
                }
                (bc, bt)
            }
        };
        let bc = if rt != Ty::Void { self.retain_if_place(bc, &rt, body)? } else { bc };
        self.lambda_depth -= 1;
        let frame = self.frames.pop().unwrap();

        let (fname, env) = (format!("lam_{id}"), format!("env_{id}"));
        let rc = self.cty(&rt)?;
        let sigp = pdecl.join(", ");
        let env_line = if frame.captures.is_empty() {
            "    (void)_envp;\n".to_string()
        } else {
            let mut fields = String::new();
            for c in &frame.captures {
                fields += &format!("    {} {};\n", self.cty(&c.ty)?, c.field);
            }
            self.typedefs += &format!("typedef struct {{\n{fields}}} {env};\n");
            format!("    {env} *_env = ({env} *)_envp;\n")
        };
        let body_line = if rt == Ty::Void { format!("    {bc};\n") } else { format!("    return {bc};\n") };
        self.protos += &format!("static {rc} {fname}({sigp});\n");
        self.lambdas += &format!("static {rc} {fname}({sigp}) {{\n{env_line}{body_line}}}\n");
        let value = if frame.captures.is_empty() {
            format!("((ar_fn){{(void *){fname}, NULL}})")
        } else {
            let e = self.tmp();
            let mut inits = String::new();
            for c in &frame.captures {
                let v = self.retain(c.outer.clone(), &c.ty)?;
                inits += &format!(" {e}->{} = {v};", c.field);
            }
            format!("({{ {env} *{e} = ({env} *)ar_alloc(sizeof({env}));{inits} (ar_fn){{(void *){fname}, {e}}}; }})")
        };
        Ok((value, Ty::Fn(ptys, Box::new(rt))))
    }

    /// `xs.map(double)` / `words.map(upper)`: wrap a named spell or builtin in a lambda.
    pub(crate) fn named_as_lambda(&mut self, name: &str, ps: &[Ty], ret: Option<&Ty>, pos: Pos) -> R<(String, Ty)> {
        let params: Vec<Param> = (0..ps.len()).map(|i| Param { name: format!("__a{i}"), ty: None, pos }).collect();
        let args = params.iter().map(|p| Expr { kind: ExprKind::Var(p.name.clone()), pos }).collect();
        let body = Expr { kind: ExprKind::Call(name.to_string(), args), pos };
        self.lambda(&params, &body, Some(ps), ret, pos)
    }

    /// Compile an argument that should be a spell taking `params`. Returns (code, its return type).
    pub(crate) fn fn_arg(&mut self, e: &Expr, params: &[Ty], ret: Option<&Ty>) -> R<(String, Ty)> {
        let ret_of = |t: Ty| match t {
            Ty::Fn(_, r) => *r,
            _ => unreachable!(),
        };
        match &e.kind {
            ExprKind::Lambda(ps, body) => {
                let (c, t) = self.lambda(ps, body, Some(params), ret, e.pos)?;
                Ok((c, ret_of(t)))
            }
            ExprKind::Var(n)
                if self.lookup(n).is_none()
                    && (self.funcs.contains_key(n) || builtins::BUILTINS.contains(&n.as_str())) =>
            {
                let (c, t) = self.named_as_lambda(n, params, ret, e.pos)?;
                Ok((c, ret_of(t)))
            }
            _ => {
                let (c, t) = self.expr(e, None)?;
                match &t {
                    Ty::Fn(ps, r) if ps == params && ret.is_none_or(|w| *w == **r || *w == Ty::Void) => Ok((c, (**r).clone())),
                    _ => {
                        let want: Vec<String> = params.iter().map(|p| p.name()).collect();
                        Err(ge(format!("expected a spell taking ({}), but this is `{}`", want.join(", "), t.name()), e.pos)
                            .hint("pass a lambda like `|x| x * 2`, or a placeholder like `_ * 2`"))
                    }
                }
            }
        }
    }

    /// C code calling the function value stored in the simple C variable `f`.
    pub(crate) fn call_fn(&mut self, f: &str, ps: &[Ty], ret: &Ty, args: &[String]) -> R<String> {
        let mut tys = vec!["void *".to_string()];
        for p in ps {
            tys.push(self.cty(p)?);
        }
        let rc = self.cty(ret)?;
        let mut a = vec![format!("({f}).env")];
        a.extend(args.iter().cloned());
        Ok(format!("(({rc} (*)({}))({f}).fn)({})", tys.join(", "), a.join(", ")))
    }

    pub(crate) fn call(&mut self, name: &str, args: &[Expr], pos: Pos, want: Option<&Ty>) -> R<(String, Ty)> {
        let arity_err = |n: usize, got: usize| {
            ge(format!("`{name}` takes {n} ingredient{}, but got {got}", if n == 1 { "" } else { "s" }), pos)
        };
        // a variable holding a spell value: `f := |x: int| x + 1` then `f(2)`
        if let Some(v) = self.lookup(name) {
            if let Ty::Fn(ps, r) = &v.ty {
                if ps.len() != args.len() {
                    return Err(arity_err(ps.len(), args.len()));
                }
                let mut codes = vec![];
                for (a, t) in args.iter().zip(ps) {
                    let c = self.expr_as(a, t)?;
                    codes.push(self.retain_if_place(c, t, a)?);
                }
                let f = self.tmp();
                let call = self.call_fn(&f, ps, r, &codes)?;
                return Ok((format!("({{ ar_fn {f} = {}; {call}; }})", v.cname), (**r).clone()));
            }
        }
        if let Some(sig) = self.funcs.get(name).cloned() {
            if sig.params.len() != args.len() {
                return Err(arity_err(sig.params.len(), args.len()));
            }
            let mut codes = vec![];
            for (a, t) in args.iter().zip(&sig.params) {
                let c = self.expr_as(a, t)?;
                codes.push(self.retain_if_place(c, t, a)?);
            }
            if codes.len() < 2 {
                return Ok((format!("g_{name}({})", codes.join(", ")), sig.ret));
            }
            // arguments are evaluated left to right on every C compiler
            let mut s = String::from("({");
            let mut names = vec![];
            for (c, t) in codes.iter().zip(&sig.params) {
                let v = self.tmp();
                s += &format!(" {} {v} = {c};", self.cty(t)?);
                names.push(v);
            }
            s += &format!(" g_{name}({}); }})", names.join(", "));
            return Ok((s, sig.ret));
        }
        if self.pending.contains(name) {
            return Err(self.unknown_name(name, pos, true));
        }
        if let Some(r) = self.builtin(name, args, pos, want)? {
            return Ok(r);
        }
        Err(self.unknown_name(name, pos, true))
    }

    pub(crate) fn interp(&mut self, parts: &[InterpPart]) -> R<String> {
        let mut pieces = vec![];
        for p in parts {
            pieces.push(match p {
                InterpPart::Lit(s) => c_lit(s),
                InterpPart::Expr(e) => {
                    let (c, t) = self.expr(e, None)?;
                    self.display(c, &t, e.pos)?
                }
            });
        }
        Ok(match pieces.len() {
            0 => c_lit(""),
            1 => pieces.pop().unwrap(),
            _ => {
                let b = self.tmp();
                let adds: String = pieces.iter().map(|p| format!(" ar_sb_add(&{b}, {p});")).collect();
                format!("({{ ar_sb {b} = {{0}};{adds} ar_sb_done(&{b}); }})")
            }
        })
    }
}
