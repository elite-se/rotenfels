//! The syntax tree of Esterel v5 programs, as written.
//!
//! Every derived statement (`await`, `abort`, `every`, …) has its own node
//! here; `core` expands them into the kernel. Every node carries the span of
//! its source text. After a syntax error, parts that could not be read are
//! left out or replaced by [`StatementKind::Error`] and [`ExprKind::Error`].

use crate::Span;

/// Every module of one file, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub modules: Vec<Module>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ident {
    pub name: String,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    pub name: Ident,
    pub declarations: Vec<Declaration>,
    /// `None` for a module without statements, which terminates at once.
    pub body: Option<Statement>,
    pub span: Span,
}

// ------------------------------------------------------------- declarations

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Declaration {
    Interface(Interface),
    Sensors(Vec<Sensor>),
    /// `relation A # B, C => D;`
    Relations(Vec<Relation>),
    Types(Vec<Ident>),
    Constants(Vec<Constant>),
    Functions(Vec<Function>),
    Procedures(Vec<Procedure>),
    Tasks(Vec<Procedure>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Input,
    Output,
    InputOutput,
    /// The signal by which a task reports that it is done.
    Return,
}

/// `input A, B : integer;`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interface {
    pub direction: Direction,
    pub signals: Vec<SignalDecl>,
    pub span: Span,
}

/// A signal of the interface or of a `signal … in`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignalDecl {
    pub name: Ident,
    /// `S := 0 : integer`.
    pub init: Option<Expr>,
    /// `None` for a pure signal.
    pub ty: Option<SignalType>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignalType {
    pub ty: Ident,
    /// `combine integer with +`: how values emitted in the same instant are
    /// combined.
    pub combine: Option<Ident>,
}

/// `sensor T : integer;`: a value without presence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sensor {
    pub name: Ident,
    pub ty: Ident,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Relation {
    /// `A # B # C`: at most one of them is present in an instant.
    Exclusion { signals: Vec<Ident>, span: Span },
    /// `A => B`: when `A` is present, so is `B`.
    Implication {
        from: Ident,
        to: Ident,
        /// `=>`, or the lecture's `->`.
        operator: Ident,
        span: Span,
    },
}

/// `constant N = 3 : integer;`, or without a value, given by the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Constant {
    pub names: Vec<Ident>,
    pub value: Option<Expr>,
    pub ty: Ident,
    pub span: Span,
}

/// `function f(integer, integer) : boolean;`, implemented by the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    pub name: Ident,
    pub parameters: Vec<Ident>,
    pub result: Ident,
    pub span: Span,
}

/// `procedure P(integer)(boolean);`, implemented by the host. Also the
/// declaration of a task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Procedure {
    pub name: Ident,
    /// Types of the parameters passed by reference.
    pub references: Vec<Ident>,
    /// Types of the parameters passed by value.
    pub values: Vec<Ident>,
    pub span: Span,
}

// --------------------------------------------------------------- statements

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Statement {
    pub kind: StatementKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StatementKind {
    Nothing,
    Pause,
    Halt,
    Emit {
        signal: Ident,
        value: Option<Expr>,
    },
    Sustain {
        signal: Ident,
        value: Option<Expr>,
    },
    /// `present S then p else q end`, or with `case`s: each case is tested
    /// in order, and `otherwise` runs if none holds.
    Present {
        cases: Vec<Case<SignalExpr>>,
        otherwise: Option<Box<Statement>>,
    },
    /// `if e then p elsif e2 then p2 else q end`.
    If {
        branches: Vec<Case<Expr>>,
        otherwise: Option<Box<Statement>>,
    },
    Sequence(Vec<Statement>),
    Parallel(Vec<Statement>),
    Loop(Box<Statement>),
    LoopEach {
        body: Box<Statement>,
        delay: Delay,
    },
    Repeat {
        count: Expr,
        body: Box<Statement>,
    },
    /// `abort p when d do q end`, or with `case`s.
    Abort {
        weak: bool,
        body: Box<Statement>,
        cases: Vec<Case<Delay>>,
    },
    /// `await d`, `await d do p end`, or with `case`s.
    Await(Vec<Case<Delay>>),
    Every {
        delay: Delay,
        body: Box<Statement>,
    },
    Suspend {
        body: Box<Statement>,
        delay: Delay,
    },
    Trap {
        traps: Vec<TrapDecl>,
        body: Box<Statement>,
        handlers: Vec<Handler>,
    },
    Exit {
        trap: Ident,
        value: Option<Expr>,
    },
    Signal {
        signals: Vec<SignalDecl>,
        body: Box<Statement>,
    },
    Var {
        variables: Vec<VarDecl>,
        body: Box<Statement>,
    },
    Assign {
        variable: Ident,
        value: Expr,
    },
    Call {
        procedure: Ident,
        references: Vec<Ident>,
        values: Vec<Expr>,
    },
    /// `run M`, `run NEW / M [signal A / B]`.
    Run {
        module: Ident,
        /// The name given to this instance, `NEW` above.
        alias: Option<Ident>,
        renamings: Vec<Renaming>,
    },
    /// What a syntax error left of a statement.
    Error,
}

/// A test and what to do when it holds. `body` is `None` where the source
/// gives none, as in `await S` or `present S else …`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case<T> {
    pub test: T,
    pub body: Option<Box<Statement>>,
    pub span: Span,
}

/// When an `await`, `abort`, `every`, `each` or `suspend` fires.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delay {
    /// Tested in the instant the statement starts, too.
    pub immediate: bool,
    /// `await 3 S`: the third instant in which `S` is present.
    pub count: Option<Expr>,
    pub signal: SignalExpr,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignalExpr {
    pub kind: SignalExprKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignalExprKind {
    Signal(String),
    /// Present in every instant.
    Tick,
    Not(Box<SignalExpr>),
    And(Box<SignalExpr>, Box<SignalExpr>),
    Or(Box<SignalExpr>, Box<SignalExpr>),
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrapDecl {
    pub name: Ident,
    /// The type of a valued trap, `trap T : integer in`.
    pub ty: Option<Ident>,
}

/// `handle T do p`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handler {
    pub trap: Ident,
    pub body: Statement,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VarDecl {
    pub name: Ident,
    pub init: Option<Expr>,
    pub ty: Ident,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenamingKind {
    Signal,
    Constant,
    Type,
    Function,
    Procedure,
    Task,
}

/// `signal A / B`: `A` takes the place of `B` of the instantiated module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Renaming {
    pub kind: RenamingKind,
    /// The text of what takes the place: a name, a literal or an operator.
    pub actual: Ident,
    pub formal: Ident,
}

// --------------------------------------------------------------------- data

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExprKind {
    /// The digits as written.
    Int(String),
    /// The number as written.
    Float(String),
    /// Without the quotes; `""` already turned into `"`.
    String(String),
    Bool(bool),
    /// A variable or a constant.
    Name(String),
    /// `?S`, the value of a signal.
    SignalValue(Ident),
    /// `??T`, the value of a trap.
    TrapValue(Ident),
    Apply {
        function: Ident,
        arguments: Vec<Expr>,
    },
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Mul,
    Div,
    Mod,
    Add,
    Sub,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}
