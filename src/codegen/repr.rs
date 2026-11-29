//! Turning values into text: `shout`/interpolation (display), `fr` (inner repr), `to_json`.

use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Mode {
    /// how values look inside containers: strings quoted, `yep`/`nope`, `nothing`
    Inner,
    /// JSON
    Json,
}

impl Compiler {
    /// The text that `shout`, `str()` and string interpolation produce.
    pub(crate) fn display(&mut self, code: String, t: &Ty, pos: Pos) -> R<String> {
        Ok(match t {
            Ty::Str => code,
            Ty::Int => format!("ar_str_int({code})"),
            Ty::Float => format!("ar_str_float({code})"),
            Ty::Bool => format!("ar_str_bool({code})"),
            Ty::Nothing => c_lit("nothing"),
            // a `?T` shows its value plainly (no quotes), or `nothing`
            Ty::Opt(i) => {
                let v = self.tmp();
                let tc = self.cty(t)?;
                let inner = self.display(format!("{v}.val"), i, pos)?;
                format!("({{ {tc} {v} = {code}; {v}.has ? {inner} : {}; }})", c_lit("nothing"))
            }
            Ty::Void => return Err(ge("this doesn't produce a value to show", pos)),
            Ty::Res(_) => {
                return Err(ge(format!("can't show a `{}` directly", t.name()), pos)
                    .hint("it might have failed - unwrap it with `try`, `??` or `peek` first"))
            }
            _ => self.build_repr(code, t, Mode::Inner, pos)?,
        })
    }

    /// Like display, but strings are quoted (used by `fr`, `aura`, containers).
    pub(crate) fn inner_repr(&mut self, code: String, t: &Ty, pos: Pos) -> R<String> {
        match t {
            Ty::Void | Ty::Res(_) => self.display(code, t, pos),
            _ => self.build_repr(code, t, Mode::Inner, pos),
        }
    }

    pub(crate) fn json(&mut self, code: String, t: &Ty, pos: Pos) -> R<String> {
        match t {
            Ty::Void | Ty::Res(_) => self.display(code, t, pos),
            _ => self.build_repr(code, t, Mode::Json, pos),
        }
    }

    fn build_repr(&mut self, code: String, t: &Ty, mode: Mode, pos: Pos) -> R<String> {
        let (b, v) = (self.tmp(), self.tmp());
        let tc = self.cty(t)?;
        let app = self.append_repr(&format!("&{b}"), &v, t, mode, pos)?;
        Ok(format!("({{ ar_sb {b} = {{0}}; {tc} {v} = {code}; {app} ar_sb_done(&{b}); }})"))
    }

    /// C statement(s) appending the text of C value `v` to the builder pointer `sb`.
    pub(crate) fn append_repr(&mut self, sb: &str, v: &str, t: &Ty, mode: Mode, pos: Pos) -> R<String> {
        let json = mode == Mode::Json;
        Ok(match t {
            Ty::Int => format!("ar_sb_int({sb}, {v});"),
            Ty::Float if json => format!("ar_sb_json_float({sb}, {v});"),
            Ty::Float => format!("ar_sb_float({sb}, {v});"),
            Ty::Bool if json => format!("ar_sb_addc({sb}, {v} ? \"true\" : \"false\");"),
            Ty::Bool => format!("ar_sb_addc({sb}, {v} ? \"yep\" : \"nope\");"),
            Ty::Str => format!("ar_sb_quote({sb}, {v});"),
            Ty::Nothing => format!("ar_sb_addc({sb}, \"{}\");", if json { "null" } else { "nothing" }),
            Ty::Fn(..) => format!("ar_sb_addc({sb}, \"{}\");", if json { "null" } else { "<spell>" }),
            Ty::Void | Ty::Res(_) => {
                return Err(ge(format!("can't show a `{}` value", t.name()), pos)
                    .hint("unwrap it with `try`, `??` or `peek` first"))
            }
            _ => {
                let f = self.repr_helper(t, mode, pos)?;
                format!("{f}({sb}, {v});")
            }
        })
    }

    /// Generates (once) `static void rp?_T(ar_sb *sb, T v)` for containers and critters.
    fn repr_helper(&mut self, t: &Ty, mode: Mode, pos: Pos) -> R<String> {
        let json = mode == Mode::Json;
        let name = format!("rp{}_{}", if json { "j" } else { "i" }, t.mangle());
        if !self.done.insert(name.clone()) {
            return Ok(name);
        }
        let tc = self.cty(t)?;
        self.protos += &format!("static void {name}(ar_sb *sb, {tc} v);\n");
        let body = match t {
            Ty::Opt(i) => {
                let inner = self.append_repr("sb", "v.val", i, mode, pos)?;
                format!("    if (!v.has) {{ ar_sb_addc(sb, \"{}\"); return; }}\n    {inner}\n", if json { "null" } else { "nothing" })
            }
            Ty::List(e) => {
                let ec = self.cty(e)?;
                let inner = self.append_repr("sb", "x", e, mode, pos)?;
                let sep = if json { "," } else { ", " };
                format!(
                    "    ar_sb_byte(sb, '[');\n    for (int64_t i = 0; i < v.len; i++) {{\n        if (i) ar_sb_addc(sb, \"{sep}\");\n        {ec} x = AR_LDATA(v, {ec})[i];\n        {inner}\n    }}\n    ar_sb_byte(sb, ']');\n"
                )
            }
            Ty::Map(k, val) => {
                let (kc, vc) = (self.cty(k)?, self.cty(val)?);
                let key = if json && **k == Ty::Int {
                    "ar_sb_byte(sb, '\"'); ar_sb_int(sb, k); ar_sb_byte(sb, '\"');".to_string()
                } else {
                    self.append_repr("sb", "k", k, mode, pos)?
                };
                let value = self.append_repr("sb", "x", val, mode, pos)?;
                let (sep, colon) = if json { (",", ":") } else { (", ", ": ") };
                format!(
                    "    ar_sb_byte(sb, '{{');\n    bool first = true;\n    for (int64_t e = 0; v.b && e < v.b->n; e++) {{\n        if (!v.b->alive[e]) continue;\n        if (!first) ar_sb_addc(sb, \"{sep}\");\n        first = false;\n        {kc} k = (({kc} *)(void *)v.b->keys)[e];\n        {vc} x = *({vc} *)(void *)(v.b->vals + e * sizeof({vc}));\n        {key}\n        ar_sb_addc(sb, \"{colon}\");\n        {value}\n    }}\n    ar_sb_byte(sb, '}}');\n"
                )
            }
            Ty::Struct(n) => {
                let fields = self.structs[n].fields.clone();
                let mut b = if json {
                    "    ar_sb_byte(sb, '{');\n".to_string()
                } else {
                    format!("    ar_sb_addc(sb, \"{n} {{{}\");\n", if fields.is_empty() { "" } else { " " })
                };
                for (i, (f, ft)) in fields.iter().enumerate() {
                    let label = if json { format!("\\\"{f}\\\":") } else { format!("{f}: ") };
                    let sep = if i + 1 < fields.len() { if json { "," } else { ", " } } else { "" };
                    let val = self.append_repr("sb", &format!("v.f_{f}"), ft, mode, pos)?;
                    b += &format!("    ar_sb_addc(sb, \"{label}\");\n    {val}\n    ar_sb_addc(sb, \"{sep}\");\n");
                }
                b += if json { "    ar_sb_byte(sb, '}');\n" } else if fields.is_empty() { "    ar_sb_addc(sb, \"}\");\n" } else { "    ar_sb_addc(sb, \" }\");\n" };
                b
            }
            _ => unreachable!("repr_helper on {t:?}"),
        };
        self.helpers += &format!("static void {name}(ar_sb *sb, {tc} v) {{\n{body}}}\n");
        Ok(name)
    }
}
