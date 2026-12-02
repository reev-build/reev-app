//! Editor services for the hub: tree-sitter syntax highlight spans per line range, tree-sitter syntax-error
//! diagnostics (the free fallback), and a per-save diagnostics runner for external checkers.
pub mod diagnostics;
pub mod highlight;
pub mod symbols;

pub use diagnostics::*;
pub use highlight::*;
pub use symbols::*;
