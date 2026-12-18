import { check, load, type CheckResult } from "@rotenfels/wasm";
import { useEffect, useMemo, useState } from "react";

const abro = `module ABRO:
input A, B, R;
output O;

loop
  [await A || await B];
  emit O
each R
end module
`;

/**
 * A first page: an editor and what `rotenfels check` says about its text.
 * The kernel view, the simulator and the state diagram come in milestone M5.
 */
export function App() {
  const [ready, setReady] = useState(false);
  const [source, setSource] = useState(abro);

  useEffect(() => {
    load().then(() => setReady(true));
  }, []);

  const result: CheckResult | undefined = useMemo(
    () => (ready ? check(source, { name: "main.strl" }) : undefined),
    [ready, source],
  );

  return (
    <main>
      <header>
        <h1>Rotenfels</h1>
        <p>An Esterel toolchain that explains itself.</p>
      </header>
      <div className="workspace">
        <textarea
          aria-label="Esterel source"
          spellCheck={false}
          value={source}
          onChange={(event) => setSource(event.target.value)}
        />
        <section aria-live="polite">
          {!result && <p>Loading…</p>}
          {result && result.diagnostics.length === 0 && (
            <p className="ok">No problems. Modules: {result.modules.join(", ") || "none"}.</p>
          )}
          {result?.diagnostics.map((diagnostic, index) => (
            <pre key={index} className={diagnostic.severity}>
              {diagnostic.rendered}
            </pre>
          ))}
        </section>
      </div>
    </main>
  );
}
