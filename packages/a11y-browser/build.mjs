/**
 * Baut `dist/` aus `src/`: ESM-JavaScript und Typdeklarationen mit `tsc`.
 *
 * Das Paket hat kein eigenes WASM-Artefakt; der Regelkern kommt aus
 * `@casoon/a11y-wasm`. `rewriteRelativeImportExtensions` macht aus den
 * `.ts`-Importen der Quellen `.js`-Importe, damit Verbraucher kein
 * Type-Stripping brauchen. `dist/` wird vorher geleert, damit keine
 * verwaisten Dateien ins Tarball geraten.
 */

import { execFileSync } from "node:child_process";
import { rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const tsc = join(root, "node_modules", "typescript", "bin", "tsc");

rmSync(join(root, "dist"), { recursive: true, force: true });
execFileSync(process.execPath, [tsc, "-p", join(root, "tsconfig.json")], {
  cwd: root,
  stdio: "inherit",
});
