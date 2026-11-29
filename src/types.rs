//! Aryan's types, and how each one is spelled in the generated C.

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Ty {
    Int,
    Float,
    Bool,
    Str,
    /// "returns nothing at all" (spells without a value)
    Void,
    /// the type of a bare `nothing` literal, before we know which `?T` it is
    Nothing,
    Struct(String),
    Opt(Box<Ty>),
    Res(Box<Ty>),
    List(Box<Ty>),
    Map(Box<Ty>, Box<Ty>),
    Fn(Vec<Ty>, Box<Ty>),
}

impl Ty {
    pub fn list(t: Ty) -> Ty {
        Ty::List(Box::new(t))
    }
    pub fn opt(t: Ty) -> Ty {
        Ty::Opt(Box::new(t))
    }
    pub fn res(t: Ty) -> Ty {
        Ty::Res(Box::new(t))
    }
    pub fn map(k: Ty, v: Ty) -> Ty {
        Ty::Map(Box::new(k), Box::new(v))
    }

    pub fn name(&self) -> String {
        match self {
            Ty::Int => "int".into(),
            Ty::Float => "float".into(),
            Ty::Bool => "bool".into(),
            Ty::Str => "str".into(),
            Ty::Void => "no value".into(),
            Ty::Nothing => "nothing".into(),
            Ty::Struct(n) => n.clone(),
            Ty::Opt(t) => format!("?{}", t.name()),
            Ty::Res(t) if **t == Ty::Void => "!".into(),
            Ty::Res(t) => format!("!{}", t.name()),
            Ty::List(t) => format!("[{}]", t.name()),
            Ty::Map(k, v) => format!("{{{}: {}}}", k.name(), v.name()),
            Ty::Fn(ps, r) => {
                let ps: Vec<String> = ps.iter().map(|p| p.name()).collect();
                if **r == Ty::Void {
                    format!("spell({})", ps.join(", "))
                } else {
                    format!("spell({}) -> {}", ps.join(", "), r.name())
                }
            }
        }
    }

    /// A C-identifier-safe name, used for generated typedefs and helpers.
    pub fn mangle(&self) -> String {
        match self {
            Ty::Int => "int".into(),
            Ty::Float => "float".into(),
            Ty::Bool => "bool".into(),
            Ty::Str => "str".into(),
            Ty::Void | Ty::Nothing => "void".into(),
            Ty::Struct(n) => format!("S_{n}"),
            Ty::Opt(t) => format!("opt_{}", t.mangle()),
            Ty::Res(t) => format!("res_{}", t.mangle()),
            Ty::List(t) => format!("list_{}", t.mangle()),
            Ty::Map(k, v) => format!("map_{}_{}", k.mangle(), v.mangle()),
            Ty::Fn(ps, r) => {
                let ps: Vec<String> = ps.iter().map(|p| p.mangle()).collect();
                format!("fn_{}_to_{}", ps.join("_"), r.mangle())
            }
        }
    }

    /// The C type. For `?T`/`!T` the typedef must be emitted first (`Compiler::cty`).
    pub fn c(&self) -> String {
        match self {
            Ty::Int => "int64_t".into(),
            Ty::Float => "double".into(),
            Ty::Bool => "bool".into(),
            Ty::Str => "ar_str".into(),
            Ty::Void | Ty::Nothing => "void".into(),
            Ty::Struct(n) => format!("S_{n}"),
            Ty::List(_) => "ar_list".into(),
            Ty::Map(..) => "ar_map".into(),
            Ty::Fn(..) => "ar_fn".into(),
            Ty::Opt(_) | Ty::Res(_) => self.mangle(),
        }
    }

    pub fn is_void_res(&self) -> bool {
        matches!(self, Ty::Res(t) if **t == Ty::Void)
    }
    pub fn is_num(&self) -> bool {
        matches!(self, Ty::Int | Ty::Float)
    }
    /// Runtime "kind" code for scalars (matches AR_INT/AR_FLOAT/AR_BOOL/AR_STR in core.c).
    pub fn kind(&self) -> Option<u8> {
        match self {
            Ty::Int => Some(0),
            Ty::Float => Some(1),
            Ty::Bool => Some(2),
            Ty::Str => Some(3),
            _ => None,
        }
    }
    pub fn is_map_key(&self) -> bool {
        matches!(self, Ty::Int | Ty::Str)
    }
}
