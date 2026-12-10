// Writes the code points the TypeScript compiler's scanner takes as identifier start and part characters, for the
// engine's port of the compiler's import pre-scan.
// Usage: node engine/parity/typescript-identifier-ranges.mts <out.txt>
import { writeFileSync } from 'node:fs';
import ts from 'typescript';

const [out] = process.argv.slice(2);
if (out === undefined) {
  throw new Error('usage: typescript-identifier-ranges.mts <out.txt>');
}

const LAST_CODE_POINT = 0x10_ff_ff;
const FIRST_NON_ASCII = 0x80;
const HEX = 16;

function rangesOf(test: (code: number) => boolean): string {
  const runs: string[] = [];
  let start: number | undefined;
  for (let code = FIRST_NON_ASCII; code <= LAST_CODE_POINT + 1; code += 1) {
    const inside = code <= LAST_CODE_POINT && test(code);
    if (inside && start === undefined) {
      start = code;
    } else if (!inside && start !== undefined) {
      runs.push(`${start.toString(HEX)}-${(code - 1).toString(HEX)}`);
      start = undefined;
    }
  }
  return runs.join(',');
}

const latest = ts.ScriptTarget.Latest;
const start = rangesOf((code) => ts.isIdentifierStart(code, latest));
const part = rangesOf((code) => ts.isIdentifierPart(code, latest));
writeFileSync(out, `start\t${start}\npart\t${part}\n`);
