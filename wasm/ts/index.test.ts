// Runs the WebAssembly build under Node.js: the same code path as in the
// browser.
import { readFileSync } from "node:fs";

import { beforeAll, expect, test } from "vitest";

import { check, kernel, load } from "./index.ts";

beforeAll(async () => {
  await load(readFileSync(new URL("../pkg/rotenfels_wasm_bg.wasm", import.meta.url)));
});

const abro = `
module ABRO:
input A, B, R;
output O;
loop
  [await A || await B];
  emit O
each R
end module
`;

test("a valid program has no diagnostics", () => {
  const result = check(abro);
  expect(result.diagnostics).toEqual([]);
  expect(result.modules).toEqual(["ABRO"]);
});

test("a diagnostic gives its place in UTF-16 for the editor", () => {
  const source = "% Größe\nmodule M:\nemit O!\nend module";
  const [diagnostic] = check(source, { name: "m.strl" }).diagnostics;
  expect(diagnostic?.code).toBe("E0001");
  expect(diagnostic?.primary.place.line).toBe(3);
  const start = diagnostic?.primary.place.startUtf16 ?? -1;
  expect(source.slice(start, start + 1)).toBe("!");
  expect(diagnostic?.rendered).toContain("m.strl:3:7");
});

test("an unknown dialect is an error", () => {
  expect(() => check(abro, { dialect: "v3" })).toThrow(/unknown dialect/);
});

test("a kernel term expands step by step", () => {
  const result = kernel("S ≫ !O");
  expect(result.diagnostics).toEqual([]);
  expect(result.steps[0]).toBe("S ≫ !O");
  expect(result.steps.at(-1)).toBe("{(↑(S ⊃ !O); 2) | (1; {(S ? (↑2; 2), 1)*})}");
  expect(kernel("S >> !O", { ascii: true }).steps[1]).toBe("S > (S :> !O)");
});

test("the kernel level rejects abbreviations, with the expansion as a fix", () => {
  const [diagnostic] = kernel("S ⇒ !O", { level: "kernel" }).diagnostics;
  expect(diagnostic?.code).toBe("E0401");
  expect(diagnostic?.fixes[0]?.edits[0]?.replacement).toBe("(1; {(S ? (↑!O; 2), 1)*})");
});
