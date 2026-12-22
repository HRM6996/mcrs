#![no_std]

extern crate alloc;

mod compile;
mod compile_options;
mod diagnostic;
mod ir;
mod layout;
mod lowering;
pub mod math;
mod parse;
mod pass;
mod program;
mod query;
mod resource;
mod syntax;
mod value;

pub use compile::{Compiled, Source, compile, compile_text};
pub use compile_options::CompileOptions;
pub use diagnostic::{Diagnostic, ErrorKind, Span, Warning, WarningKind};
pub use layout::{Bank, TypeConflict, VariableLayout, VariableSlot};
pub use parse::parse;
pub use program::{Accesses, Expression, Instr, Program, Reg};
pub use query::{
    Argument, Arguments, Literal, LiteralKey, QueryBinding, QueryDeclaration, QueryError,
    QueryHost, QueryRegistry, QueryScope, QuerySlot, Resolution, SlotKey, UseContext,
};
pub use resource::{ResourceArray, ResourceSet};
pub use syntax::{BinaryOp, Body, Expr, ExprKind, Stmt, StmtKind, Syntax, UnaryOp, VariableSpace};
pub use value::{Milestone, Rate, Resource, ResourceKind, Value, ValueType, string_hash};
