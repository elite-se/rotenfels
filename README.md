# Rotenfels

This is a port of [esterel](https://www-sop.inria.fr/meije/esterel/esterel-eng.html) into Rust. 
The name stems from the German mountain [Rotenfels](https://de.wikipedia.org/wiki/Rotenfels) which is formed from the same red volcanic rock as the [Massif de l'Esterel](https://en.wikipedia.org/wiki/Massif_de_l%27Esterel) in France.

The goal is a toolchain that explains itself: errors as helpful as the Rust
compiler's, the kernel language and the constructive analysis made visible,
and C and LLVM IR as output. See [PLAN.md](PLAN.md) for the design, the
milestones and the open questions. The sister project
[lustre](https://github.com/elite-se/lustre) has the same structure.

Status: milestone M0. `rotenfels check` parses Esterel v5 programs of one or
more files and reports syntax errors and problems between modules.
`rotenfels kernel` reads a term of the kernel calculus and shows it at both
levels: compact, with the lecture's abbreviations, and expanded to the kernel.

## Packages

| Package | What it is |
|---|---|
| `parser/` | ANTLR grammars (Esterel, kernel), generated parsers, ASTs, syntax diagnostics (Rust) |
| `core/` | The frontend: modules, types, kernel terms, constructive semantics, circuits (Rust) |
| `codegen/` | C and LLVM IR from circuits (Rust) |
| `verify/` | Simulator, explanations, state machines, proofs (Rust) |
| `cli/` | The `rotenfels` command (Rust) |
| `wasm/` | WebAssembly bindings, and their TypeScript wrapper |
| `web/` | Web app (React, Vite) |

## Setup

[mise](https://mise.jdx.dev) pins every tool in `mise.toml`: Rust, Node.js, pnpm,
moon, Java and Z3.

```sh
mise install
pnpm install
```

The commands below assume a shell with mise activated. Without activation, put
`mise exec --` in front of them.

## Tasks

[moon](https://moonrepo.dev) runs every task and caches the results.

```sh
moon run :build :test :lint :format   # in all packages
moon run parser:test                  # one task in one package
moon ci                               # what CI runs: only what a change affects
moon run web:dev                      # dev server for the web app
```

Try the CLI:

```sh
cargo run -p rotenfels-cli -- check core/tests/corpus/lecture/abro.strl
cargo run -p rotenfels-cli -- check core/tests/corpus/lecture/peoplecounter.strl \
    core/tests/corpus/lecture/conditioner.strl core/tests/corpus/lecture/counter.strl
cargo run -p rotenfels-cli -- check core/tests/ui/E0103-recursive-run.strl
cargo run -p rotenfels-cli -- explain E0103
cargo run -p rotenfels-cli -- kernel --steps --term 'S ≫ (!O; 1)'
cargo run -p rotenfels-cli -- kernel --ascii --level kernel --term 'S >> !O'
```

## Diagnostics

Every error and warning has a code, and `rotenfels explain <code>` describes
it. `core/tests/ui/` holds one small program per case, next to a snapshot of
what the user sees. After an intended change to a message, regenerate the
snapshots and review the diff:

```sh
BLESS=1 cargo test -p rotenfels-core --test ui
```

`core/tests/corpus/lecture/` holds the examples of the lecture that guides what
Rotenfels shows: ABRO, SPEED, the people counter, the vending machine, and the
programs that the constructive semantics accepts or rejects.

## Changing a grammar

The grammars are in `parser/grammar/`: `Esterel.g4` for programs and
`Kernel.g4` for kernel terms. The Rust code generated from them is not
checked in: `moon run parser:generate` writes it to `parser/src/generated/`,
and every Rust task of the parser runs that first. A plain `cargo build` on a
fresh checkout fails until moon has run once. Generating needs Java, which mise
installs.
