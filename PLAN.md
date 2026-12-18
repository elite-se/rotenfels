# Rotenfels: plan

Status: M0 (scaffold and parser spike) in progress.
Last updated 2026-12-18.

## 1. Goal

An Esterel toolchain that explains itself. It parses Esterel v5 programs,
runs them, proves properties about them, and compiles them to C and LLVM IR.
It ships as a CLI and as a web app that does everything in the browser.

The official compiler accepts or rejects a program, and its messages assume
that the reader knows the constructive semantics. Rotenfels shows its work
instead:

- the program in the kernel language, in the notation of the broadcasting
  calculus;
- for each reaction, why each signal is present or absent, as the facts that
  the `must` and `can` analyses derived, and the rules that built the
  transition;
- for a rejected program, which kind of problem it has (not reactive, not
  deterministic, or logically correct but not constructive), with the
  statements, the signals and an input that show it;
- the state machine of a program, such as the Mealy machine of ABRO.

Its errors and warnings should be as helpful as the Rust compiler's, as in the
sister project [lustre](https://github.com/elite-se/lustre).

The lecture *Softwareentwicklung für Eingebettete Systeme* (A. Knapp),
chapter "Esterel", is the guide to what users should see. It is not the
reference for the semantics; Berry's books are (section 10).

## 2. Decisions

| Topic | Decision | Reason |
|---|---|---|
| Implementation language | Rust | As in lustre: sum types for ASTs and terms, small WASM output. |
| Repository shape | lustre's: moon v2, mise, one Cargo and one pnpm workspace | One way of working across both projects. |
| Parser | ANTLR 4 grammars, Rust target via `antlr4rust` | As in lustre, whose M0 spike proved it. See risk R1. |
| Kernel text | A second grammar, `Kernel.g4`, for the calculus; one grammar for both levels | Kernel terms can be written, read back and tested on their own. One grammar with a check after parsing gives better messages than two that repeat each other. See section 4.3. |
| Language | Esterel v5 (v5.91, the *Esterel v5 Language Primer*) | The language of the INRIA compiler and of the lecture. |
| Dialects | Several can exist, each with its own feature flags; `v5` is the default | v7 and HipHop.js differ in details. Same model as lustre. |
| Frontend and backends | `core` is the frontend; backends read its IRs and never the AST | The hard part of Esterel (preemption, traps, parallel scheduling, causality) is solved once, in `core`. |
| Intermediate forms | Kernel terms at two levels (**compact** and **kernel**), and the **circuit**; all public | Analysis and explanations work on terms; proofs and code generation on circuits. See sections 4.3 and 5.2. |
| Code generation | C first, then LLVM IR as text (`.ll`) | No LLVM libraries to link: simple CI, and it builds for WASM. A linked LLVM is only worth it for a JIT. |
| Solver access | As in lustre: an abstract, async SMT-LIB session; `core` contains no solver | Works natively and in the browser. |
| Diagnostics | Rust-compiler style: stable codes, labelled spans, notes, concrete fixes | The point of the project. See section 5.4. |
| File extension | `.strl` | The extension of the official compiler. |

## 3. Repository layout

Seven top-level packages. Each is a moon project with its own `moon.yml`.

```
rotenfels/
├── .moon/                  # workspace.yml, toolchains.yml, inherited Rust tasks
├── mise.toml               # pinned versions of every tool
├── Cargo.toml              # Cargo workspace: parser, core, codegen, verify, cli, wasm
├── pnpm-workspace.yaml     # pnpm workspace: wasm, web
├── PLAN.md
│
├── parser/   # ANTLR grammars (Esterel, kernel), generated parsers, ASTs, spans, syntax diagnostics
├── core/     # frontend: resolve, typecheck, kernel expansion, term semantics, circuits
├── codegen/  # C and LLVM IR from circuits
├── verify/   # simulator and prover: reactions, explanations, SMT layer, engines
├── cli/      # the `rotenfels` command, and the subprocess solver session
├── wasm/     # wasm-bindgen facade over core, codegen and verify, plus its TS wrapper
└── web/      # React + Vite app
```

Dependencies point one way:

```
parser ← core ← codegen ← cli, wasm
              ← verify  ← cli, wasm
wasm ← web
```

`codegen` and `verify` depend on `core` only, never on each other. Everything
except `cli` compiles to WASM: no I/O, no processes. The web app can then
show the generated C next to the source.

Boundaries that are not needed yet are modules, not packages, as in lustre.

## 4. Language

### 4.1 Dialects

A **dialect** is a named variant of Esterel. The first is `v5`, the default.
Feature flags belong to a dialect, as in lustre (lustre's PLAN.md, section
4.1): a flag exists only where a choice is real, and the grammar accepts the
permissive form, so that a check after parsing can name the flag that rules
a construct out.

Candidates for later dialects: `v7` (Esterel Technologies; `emit next`,
`if` as `present`, multiclock) and `hiphop` (HipHop.js).

### 4.2 Esterel v5

Everything that the lecture uses, in the order of the milestones:

| Construct | Milestone |
|---|---|
| `module`, `input`, `output`, `inputoutput`, `sensor`, `relation` (`#`, `=>`) | M0 parse, M2 check |
| `nothing`, `pause`, `halt`, `emit`, `sustain`, `present` (with `case`), `if` | M0 parse, M2 check |
| `;`, `\|\|`, `[ ]`, `loop`, `loop … each`, `repeat … times`, `every` | M0 parse, M2 check |
| `abort`, `weak abort`, `when immediate`, `when case`, `await` (with count and `case`) | M0 parse, M2 check |
| `suspend`, `trap` (with `handle`), `exit`, local `signal`, `var`, `:=` | M0 parse, M2 check |
| Valued signals, `?S`, `combine T with f` | M0 parse, M2 check |
| `run M [signal A / B; …]` | M0 parse, M2 expand |
| Host language: `type`, `constant`, `function`, `procedure`, `call` | M0 parse, M2 check, M7 link |
| `task`, `exec`, `return` | later |
| Several modules in several files, as `esterel a.strl b.strl -B main` | M1 |

### 4.3 The kernel

Every statement is an abbreviation of a kernel statement (Write Things Once:
expansion grows the program only linearly). Rotenfels writes kernel terms in
the notation of the broadcasting calculus, as Berry's book and the lecture
do, at two levels.

**The kernel.** What the term semantics and the circuit translation work on
(`core::kernel::Term`):

| Statement | Calculus | ASCII | Meaning |
|---|---|---|---|
| `nothing` | `0` | | terminates at once |
| `pause` | `1` | | waits for the next instant |
| `emit s` | `!s` | | makes `s` present in this instant |
| `present s then p else q end` | `s ? p, q` | | tests `s` |
| `suspend p when s` | `s ⊃ p` | `s :> p` | freezes `p` in instants where `s` is present |
| `p ; q` | `p; q` | | sequence |
| `p \|\| q` | `p \| q` | | synchronous parallel |
| `loop p end` | `p*` | | loop; `p` must not terminate at once |
| `trap t in p end` | `{p}` | | trap; `exit t` is a code `k ≥ 2` |
| (exit) | `k` | | leaves `k − 1` traps: `2` the innermost |
| (shift) | `↑p` | `^p` | adds one to the exit codes of `p`, to put it under one more trap |
| `signal s in p end` | `p \ s` | | local signal |

**The compact kernel.** The kernel with the abbreviations of the lecture's
slide 359 (`core::kernel::Compact`). Each unfolds into its definition on the
slide, which may use other abbreviations:

| Statement | Abbreviation | ASCII | Definition |
|---|---|---|---|
| `suspend p when immediate s` | `s ·⊃ p` | `s .:> p` | `{(s ? 1, 2)*}; s ⊃ p` |
| `await immediate s do p end` | `s ·⇒ p` | `s .=> p` | `{(s ? (↑p; 2), 1)*}` |
| `await s do p end` | `s ⇒ p` | `s => p` | `1; s ·⇒ p` |
| `weak abort p when immediate s` | `s ·> p` | `s .> p` | `{(↑p; 2) \| s ·⇒ 2}` |
| `weak abort p when s` | `s > p` | `s > p` | `{(↑p; 2) \| s ⇒ 2}` |
| `abort p when immediate s` | `s ·≫ p` | `s .>> p` | `s ·> (s ·⊃ p)` |
| `abort p when s` | `s ≫ p` | `s >> p` | `s > (s ⊃ p)` |

Esterel expands to the compact kernel first (M2), so each derived statement
is still one recognisable term; the abbreviations then unfold to the kernel,
one definition at a time. `rotenfels kernel --steps` shows every step:

```
compact  S ≫ (!O; 1)
       →  S > (S ⊃ (!O; 1))
       →  {(↑(S ⊃ (!O; 1)); 2) | S ⇒ 2}
       →  {(↑(S ⊃ (!O; 1)); 2) | (1; S ·⇒ 2)}
kernel   {(↑(S ⊃ (!O; 1)); 2) | (1; {(S ? (↑2; 2), 1)*})}
```

Both levels are one Rust type, `Term<A>`, whose parameter is what a term may
hold beyond the kernel: nothing (`Pure`, an empty enum) or `Abbreviation`. A
backend matches a kernel term with one extra arm, `Abbreviation(pure) =>
match *pure {}`.

**Text.** `parser/grammar/Kernel.g4` reads both levels, in Unicode or ASCII.
A check after parsing rejects abbreviations where only the kernel is
allowed (`E0401`, with the expansion as its fix), and exits that leave more
traps than surround them (`E0402`). What `Display` writes, the grammar reads
back to the same term.

**Notation.** The lecture does not say how tightly the operators bind. Ours,
loosest first: `s ? p, q`; `p | q`; `p; q`; the operators with one operand
(`s ⊃ p`, `↑p`, `p \ s`, the abbreviations), whose operand is an atom; and
the atoms `0`, `!s`, `{p}`, `p*`. As in the lecture, a sequence inside a
parallel or a branch of `?` is put in parentheses: `{(↑p; 2) | s ·⇒ 2}`.

Data (variables, valued signals, host functions) extends the kernel with
assignments, `if` on data, and emissions with values. The calculus has no
notation for these; we will define one in M2. The pure kernel is what the
causality analyses reason about.

### 4.4 Data

v5 has `boolean`, `integer`, `float`, `double` and `string`, and imports every
other type, function and procedure from the host language. What `integer`
means in the simulator, the prover and the generated C is open (section 9).

## 5. Architecture

### 5.1 Pipeline

```
source text
  → parse               (parser)   AST with spans, syntax diagnostics
  → modules             (core)     resolve module names across files; expand `run`
  → resolve + typecheck (core)     signals, variables, traps, host declarations
  → expand              (core)     derived statements → compact kernel, spans kept
  → unfold              (core)     compact kernel → kernel, one definition at a time
  ├→ term semantics     (core)     must / can, constructive reactions, residual terms
  │    → simulator, "why", explicit-state analysis, state machines   (verify)
  └→ circuit            (core)     Berry's circuit translation, wires linked to statements
       → C, LLVM IR                                                   (codegen)
       → transition system → BMC, k-induction, IC3                    (verify)
```

### 5.2 Three semantics, two forms

Berry gives three equivalent presentations of the constructive semantics.
Rotenfels uses each for what it is best at:

| Semantics | Form | Used for |
|---|---|---|
| Logical (SOS rules, logical coherence) | kernel term | Classifying a rejected program: no coherent status (not reactive), or several (not deterministic). Exhaustive, so for small programs and single reactions. |
| Constructive behavioural (`must` / `can`) | kernel term | Accepting or rejecting a reaction; the simulator; explaining why a signal is present or absent. |
| Circuit | circuit | Constructiveness of the whole program over all reachable states; proofs; code generation. |

**Analyse and explain on terms, prove and compile on circuits.** A term
explains in source terms: "`S` must be emitted because this `emit` is
reached; `T` cannot be, because its only `emit` is behind `present S else`".
A circuit is the symbolic transition system that proofs need: its registers
are the active `pause` statements. When a check on circuits fails, its
counterexample is replayed on terms to explain it.

Terms also handle schizophrenia (a statement left and re-entered in one
instant) without effort: each re-entry is a fresh subterm. The circuit
translation must duplicate such statements; see risk R2.

**The two forms check each other.** Berry proves the semantics equivalent
for pure Esterel, so a reaction where the term semantics and the circuit
disagree is a bug in one of them. Every recorded run is replayed through
both (section 6). The C code is the third party: compiled and run on the same
inputs, it must agree too. What is proved is what runs.

### 5.3 What users see

| Command / view | Shows |
|---|---|
| `rotenfels check` | Every problem, Rust-style. |
| `rotenfels kernel` | A program or a term at both levels, compact and kernel, in calculus notation, e.g. `1; !O1; (1; ((I1 ? !O2, 0) \| (I3 ? 0, !O3)))*`. `--steps` shows each unfolding, `--ascii` the ASCII operators. |
| `rotenfels sim` | A run, one instant per row. With `--explain`: per instant, the iterations of `out(P, I)` (which signals became `+` or `−` and why), the rules that built the transition, and the residual program. |
| `rotenfels why S --at N` | Why signal `S` was present or absent in instant `N`. |
| `rotenfels graph` | The state machine (explicit states, guards over inputs), as text or DOT. |
| `rotenfels compile --target c\|llvm` | Generated code, with `#line` directives or debug info that point at the `.strl` source. |
| `rotenfels prove` | Verdicts of properties; counterexamples as runs over the user's signals. |
| `rotenfels explain E0301` | The long-form text of a code. |

The web app shows the same data: an editor with diagnostics, the kernel
view, a simulator whose instants can be expanded into their derivation, and
the state machine as a diagram.

### 5.4 Diagnostics

The rules of lustre's section 5.3 hold: diagnostics are data, spans survive
every stage, everything is reported in one run, every code has a long-form
explanation, and `core/tests/ui/` holds a snapshot of each.

The causality errors are where Rotenfels has to be best. Target output for
the program `present O then nothing end; emit O` (codes and wording not
final):

```
error[E0301]: the status of `O` cannot be decided without guessing
 --> p9.strl:3:11
  |
3 |   present O then
  |           ^ the test needs the status of `O` ...
4 |     nothing
5 |   end;
6 |   emit O
  |   ------ ... but `O` can only be emitted after the test
  |
  = note: in instant 1, for every input
  = note: the program is logically correct: `O` present is its only coherent
          status. Constructive semantics still rejects it, because no derivation
          reaches it without assuming it first.
  = help: `rotenfels sim --explain` shows the analysis step by step
```

Kinds of rejection, each with its own code:

- **not reactive**: no coherent status (`present O else emit O end`);
- **not deterministic**: several (`present O then emit O end`);
- **not constructive**: logically correct, but only by guessing (P8, P9,
  P10, P11 of the lecture);
- **instantaneous loop**: a loop body that can terminate in the instant it
  starts, with the path that takes no time;
- **write conflict**: two emissions of a valued signal without `combine`, two
  parallel branches that share a variable.

For each, the diagnostic names the signals involved, points at the `present`
and `emit` statements that form the cycle, and gives an input that triggers
it, since many problems occur only for some inputs.

### 5.5 Packages

**parser.** Two grammars, `Esterel.g4` and `Kernel.g4`, and the generated
code. Public API: source text in, AST and syntax diagnostics out, for each
grammar (`parse`, `parse_kernel`). No ANTLR type appears in it. As the lowest
package, it defines the span, source and diagnostic types and their text
renderer; `core` re-exports them. Generated code is not checked in; see the
README.

**core.** The frontend: modules, names, types, kernel expansion, the term
semantics, the circuit translation. Two public IRs: `kernel::Term` and (from
M6) `circuit::Circuit`. Plain enums: a backend matches them exhaustively, so
a new construct fails to compile until every backend handles it.

**codegen.** Reads circuits only. `c` and `llvm` modules.

**verify.** The simulator (on terms), explicit-state exploration and state
machines (on terms), and the prover (on circuits) with lustre's solver
session design (lustre's PLAN.md, section 5.2).

**cli.** Binary `rotenfels`. The subprocess solver session lives here.

**wasm / web.** As in lustre.

## 6. Testing

- `parser/tests/`: the shape of the AST for each construct.
- `core/tests/corpus/lecture/`: the programs of the lecture, read together as
  one program without a single diagnostic.
- `core/tests/ui/`: one small program (`.strl`) or kernel term (`.kernel`)
  per diagnostic, next to a snapshot of what the user sees. `BLESS=1 cargo test -p rotenfels-core --test ui`.
- `core/tests/corpus/`: valid programs with recorded runs. Each run is
  replayed on terms and on circuits, and, from M7, by the compiled C.
- Oracle: the official v5.92 compiler where it still runs, HipHop.js where it
  does not (section 9).

## 7. Milestones

| | Milestone | Done when |
|---|---|---|
| M0 | Scaffold and parser spike | The workspace builds under moon; the grammar parses every program of the lecture; `rotenfels check` reports syntax errors. |
| M1 | Full v5 syntax and syntax diagnostics | lustre's error strategy and targeted messages; several files per program; `-B main`. |
| M2 | Frontend | Names, types, traps, `combine`, `relation`; `run` expanded with renaming; expansion of Esterel to the compact kernel; `rotenfels kernel` on programs; a notation for data. |
| M3 | Constructive reactions | `must` / `can`, `out(P, I)`, transitions and residual terms; `rotenfels sim` and `--explain`; causality diagnostics per reaction. |
| M4 | Logical correctness and states | Classification of rejected programs; static check of instantaneous loops; explicit-state exploration; `rotenfels graph`; whole-program constructiveness for small pure programs. |
| M5 | Web app | Editor, kernel view, simulator with explanations, state diagram. |
| M6 | Circuits | Circuit translation with schizophrenia handled; circuit simulator; term-versus-circuit replay of the corpus. |
| M7 | C | `rotenfels compile --target c`; host functions; compiled-versus-simulated replay. |
| M8 | Proofs | Property syntax (section 9); BMC, k-induction, IC3 over SMT; counterexamples explained on terms. |
| M9 | LLVM IR | `--target llvm`, with debug info. |

Later: tasks (`exec`), the `v7` dialect, a scheduled control-flow IR between
circuits and code if the circuit code is too slow.

### 7.1 M0 results

- The workspace has its seven packages, moon tasks and CI; `moon run :build
  :test :lint :format` and the TypeScript tasks pass.
- `parser/grammar/Esterel.g4` covers the statements of section 4.2, and the
  AST has a node for each. It reads all the lecture's programs
  (`core/tests/corpus/lecture/`), including the people counter over three
  files.
- `core` checks modules across files: `E0101` (declared twice), `E0102`
  (`run` of an unknown module, with a fix for a wrong case), `E0103` (a cycle
  of `run`s, shown as its chain).
- Kernel terms at both levels (section 4.3): `core::kernel::{Term, Compact}`,
  the abbreviations of slide 359 and their step-by-step unfolding, tested
  against the slides (351, 357, 359). `Kernel.g4` reads them back, in
  Unicode or ASCII; `E0401` and `E0402` check them. `rotenfels kernel`
  shows a term at both levels. Expanding Esterel to them is M2.
- `codegen` and `verify` are documented stubs.
- The web app is an editor that shows the diagnostics of `check`, to prove
  the path from Rust to the browser. The real app is M5.
- Syntax errors use ANTLR's own messages, reworded only lightly. The
  snapshot `core/tests/ui/E0002-missing-semicolon.stderr` shows the baseline
  that M1 must beat: one missing `;` gives three errors, and none says that
  a `;` is missing.

## 8. Risks

- **R1: `antlr4rust` is not an official ANTLR target.** Same as lustre. The
  `parser` API limits the damage if it has to be replaced.
- **R2: Schizophrenia in the circuit translation.** Re-entered statements
  need duplicated circuitry, and getting it wrong breaks the equivalence
  with the term semantics. The replay of section 6 is the guard; the
  literature has known-good translations (Berry's book, Tardieu and de
  Simone).
- **R3: State explosion.** Explicit states (M4) grow exponentially, which is
  why Esterel v3's automata were abandoned. They are for explanation and
  small programs; anything large goes through circuits.
- **R4: Whole-program constructiveness is costly.** v5 checks it with BDDs
  over reachable states. We will use SAT/SMT; how far that scales is open.
- **R5: No maintained reference compiler.** The v5.92 binaries are old and
  32-bit. See open question 1.

## 9. Open questions

1. **Oracle.** v5.92 defines the semantics we target but may not run on
   current systems; HipHop.js is maintained but its language differs.
   Proposal: v5.92 in a container as the reference, HipHop.js where v5.92
   fails.
2. **Property syntax.** v5 has none. Xeve-style observer modules, which emit
   a violation signal, need no new syntax; a `check` statement behind a flag
   is easier to read. Proposal: observers first, `check` as a flag later.
3. **Sharing code with lustre** (diagnostics, solver session, SMT layer,
   engines). Proposal: copy now, extract shared crates once both have
   settled. M0 copied the diagnostic and source types.
4. **`integer`.** Mathematical in the simulator and prover, or C's `int`?
   Proposal: 32-bit signed, with overflow an error in the simulator and a
   property the prover checks, so that all three agree with the C code.
5. **Host functions in the simulator.** Imported functions have no body.
   Options: a prelude of common ones, implementations given in JavaScript
   (web) or a shared library (CLI), or values entered by hand.

## 10. References

- Gérard Berry. *The Esterel v5 Language Primer*, v5.91, 2000.
- Gérard Berry. *The Constructive Semantics of Pure Esterel*, draft book
  v3.0, 1999.
- Gérard Berry. *The Foundations of Esterel*. In: Proof, Language and
  Interaction, MIT Press, 2000.
- Benveniste, Caspi, Edwards, Halbwachs, Le Guernic, de Simone. *The
  Synchronous Languages Twelve Years Later*. Proc. IEEE 91(1), 2003.
- Olivier Tardieu, Robert de Simone. *Curing Schizophrenia by Program
  Rewriting in Esterel*. MEMOCODE 2004.
- Stephen A. Edwards. *The Columbia Esterel Compiler* (CEC).
- Manuel Serrano, Gérard Berry. *HipHop.js*.
- Alexander Knapp. *Softwareentwicklung für Eingebettete Systeme*, lecture,
  chapter "Esterel" (the guide for section 1).
