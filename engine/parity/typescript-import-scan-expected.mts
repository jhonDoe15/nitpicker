// Writes what the structure analyzer's sibling scan reads from each text, for comparison with
// `nitpicker-engine typescript-import-scan`.
// Usage: node engine/parity/typescript-import-scan-expected.mts <cases.json> <out.json>
// The cases file maps a case name to a file's text; the answer maps it to `{imports, reexports}`.
import { readFileSync, writeFileSync } from 'node:fs';
import { scannedText } from '../../languages/typescript/preset/unused-api/workspace/import-scans/scanned-text.mts';

const [list, out] = process.argv.slice(2);
if (list === undefined || out === undefined) {
  throw new Error('usage: typescript-import-scan-expected.mts <cases.json> <out.json>');
}

const cases: Record<string, string> = JSON.parse(readFileSync(list, 'utf8'));
const answers = Object.fromEntries(
  Object.entries(cases).map(([name, text]) => {
    const { imports, reexports } = scannedText(text);
    return [name, { imports, reexports }];
  }),
);
writeFileSync(out, `${JSON.stringify(answers, undefined, 1)}\n`);
