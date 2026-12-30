import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { typedFindings } from '../../../languages/typescript/preset/structure/test-support/typed-findings.mts';

const [directory = '', rule = '', out = ''] = process.argv.slice(2);
const root = path.resolve(directory);
const own = path.join(root, 'nitpicker.config.json');
const configured: object = existsSync(own) ? JSON.parse(readFileSync(own, 'utf8')) : {};
const manifest = path.join(root, 'package.json');
const added = !existsSync(manifest);

if (added) {
  writeFileSync(manifest, JSON.stringify({ name: 'proof-case', private: true }));
}
try {
  const found = typedFindings(root, [rule], { ...configured, exceptions: [] });
  const failed = found.find(({ classification }) => classification === 'tool-error');
  if (failed !== undefined) {
    throw new Error(`an empty result would read as clean: ${failed.message}`);
  }
  const findings = found.map(({ path: file, location, message }) => ({
    file,
    rule,
    line: location?.line ?? 0,
    column: location?.column ?? 0,
    message,
  }));
  writeFileSync(out, JSON.stringify({ findings }));
} finally {
  if (added) {
    rmSync(manifest, { force: true });
  }
}
