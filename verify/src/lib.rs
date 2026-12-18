//! Running and checking Esterel programs. See PLAN.md, sections 5.2 and 5.3.
//!
//! - The simulator (milestone M3) runs reactions on kernel terms with the
//!   constructive behavioural semantics: per instant, the fixpoint of `must`
//!   and `can` over the signals, then the transition to the residual term.
//!   Every reaction can be explained: which facts made each signal present or
//!   absent, and which rules built the transition.
//! - Explicit-state exploration (M4) enumerates the residual terms that a
//!   program reaches, which gives its state machine and, for small pure
//!   programs, a check of constructiveness for every reachable state.
//! - The prover (M8) works on circuits, through an SMT-LIB solver session as
//!   in lustre; its counterexamples are replayed on terms to explain them.
//!
//! Like `core`, this crate does no I/O, so that it compiles to WebAssembly.
