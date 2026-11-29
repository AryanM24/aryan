//! The abstract syntax tree: what the parser produces. This file is the whole language on one page.

use crate::error::Pos;

#[derive(Debug, Clone)]
pub enum TypeExpr {
    Named(String, Pos),
    /// `?T`
    Opt(Box<TypeExpr>),
    /// `!T`, or bare `!` (can fail, returns nothing)
    Res(Option<Box<TypeExpr>>),
    /// `[T]`
    List(Box<TypeExpr>),
    /// `{K: V}`
    Map(Box<TypeExpr>, Box<TypeExpr>),
    /// `spell(A, B) -> R`
    Fn(Vec<TypeExpr>, Option<Box<TypeExpr>>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinOp {
    Add, Sub, Mul, Div, Mod, Pow, Concat, Eq, Ne, Lt, Le, Gt, Ge, And, Or, In,
}

impl BinOp {
    pub fn symbol(self) -> &'static str {
        use BinOp::*;
        match self {
            Add => "+", Sub => "-", Mul => "*", Div => "/", Mod => "%", Pow => "^", Concat => "++",
            Eq => "==", Ne => "!=", Lt => "<", Le => "<=", Gt => ">", Ge => ">=", And => "and",
            Or => "or", In => "in",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub pos: Pos,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub ty: Option<TypeExpr>,
    pub pos: Pos,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(Vec<InterpPart>),
    Nothing,
    Var(String),
    Call(String, Vec<Expr>),
    /// `x.spell(args)` == `spell(x, args)`
    Method(Box<Expr>, String, Vec<Expr>),
    Field(Box<Expr>, String),
    StructLit(String, Vec<(String, Expr, Pos)>),
    /// `[a, b, c]`
    List(Vec<Expr>),
    /// `{k: v, ...}`
    MapLit(Vec<(Expr, Expr)>),
    /// `xs[i]`, `m[k]`, `xs[mask]`, `xs[a..b]`
    Index(Box<Expr>, Box<Expr>),
    /// `a..b` / `a..=b` (either end can be missing inside `[...]`)
    Range(Option<Box<Expr>>, Option<Box<Expr>>, bool),
    /// `|x, y| expr`
    Lambda(Vec<Param>, Box<Expr>),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    /// `cond ? a : b`
    Ternary(Box<Expr>, Box<Expr>, Box<Expr>),
    /// `try x` - unwrap or pass the failure/nothing up to the caller
    Try(Box<Expr>),
    /// `x ?? fallback`
    Default(Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone)]
pub enum InterpPart {
    Lit(String),
    Expr(Expr),
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Let { name: String, mutable: bool, ty: Option<TypeExpr>, value: Expr, #[allow(dead_code)] pos: Pos },
    Assign { target: Expr, op: Option<BinOp>, value: Expr, #[allow(dead_code)] pos: Pos },
    Expr(Expr),
    Yeet(Option<Expr>, Pos),
    Oops(Expr, Pos),
    If { cond: Expr, then: Block, els: Option<Block> },
    While { cond: Expr, body: Block },
    /// `chant x in xs`, `chant i, x in xs`, `chant i in 0..n`, `chant k, v in map`
    For { var: String, var2: Option<String>, iter: Expr, body: Block },
    Break(Pos),
    Continue(Pos),
    Peek { name: String, value: Expr, then: Block, err_name: Option<String>, els: Option<Block>, pos: Pos },
}

pub type Block = Vec<Stmt>;

#[derive(Debug, Clone)]
pub struct Field {
    pub name: String,
    pub ty: TypeExpr,
    pub pos: Pos,
}

#[derive(Debug, Clone)]
pub struct Func {
    pub name: String,
    pub params: Vec<Field>,
    pub ret: Option<TypeExpr>,
    pub body: Block,
    pub pos: Pos,
    /// written as `spell f(x: int) => expr` (return type may be inferred)
    pub arrow: bool,
}

#[derive(Debug, Clone)]
pub struct StructDef {
    pub name: String,
    pub fields: Vec<Field>,
    pub pos: Pos,
}

#[derive(Debug, Default)]
pub struct Program {
    pub funcs: Vec<Func>,
    pub structs: Vec<StructDef>,
    /// top-level statements (script mode: no `spell main()` needed)
    pub script: Vec<Stmt>,
}
