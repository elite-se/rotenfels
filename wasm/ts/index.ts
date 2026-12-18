/**
 * The Rotenfels toolchain in WebAssembly, with typed results.
 *
 * Call `load` once before anything else.
 */
import initWasm, * as raw from "../pkg/rotenfels_wasm.js";

import type {
  CheckResult,
  DiagnosticReport,
  FixReport,
  KernelResult,
  KernelSettings,
  Settings,
} from "./generated.ts";

// The shapes come from the Rust types; see src/bin/typescript.rs.
export type * from "./generated.ts";

/** Shorter names for the types that the API returns. */
export type Diagnostic = DiagnosticReport;
export type Fix = FixReport;
export type { CheckResult, KernelResult, KernelSettings, Settings };

/**
 * Loads the WebAssembly module. In a browser it is fetched next to this
 * module; elsewhere, pass its bytes.
 */
export async function load(module?: BufferSource): Promise<void> {
  await initWasm(module === undefined ? undefined : { module_or_path: module });
}

/** Parses and checks a program, and reports every problem found. */
export function check(source: string, settings: Settings = {}): CheckResult {
  return JSON.parse(raw.check(source, JSON.stringify(settings)));
}

/**
 * Reads a term of the kernel calculus and expands it: `steps` holds the term
 * as read, then each step of the expansion, the last being the kernel.
 */
export function kernel(source: string, settings: KernelSettings = {}): KernelResult {
  return JSON.parse(raw.kernel(source, JSON.stringify(settings)));
}
