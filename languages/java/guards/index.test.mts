import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { readGuardFindings } from './index.mts';

const roots: string[] = [];
afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

const SHARED = Array.from({ length: 12 }, (_, at) => `    total += rate(${String(at)});`).join(
  '\n',
);
const PAIRS = [
  ['src/main/java/A.java', '../b/src/main/java/B.java'],
  ['../../../outside/C.java', '../../../outside/D.java'],
];

function moduleWithClones(): { readonly module: string; readonly reportRoot: string } {
  const base = mkdtempSync(path.join(tmpdir(), 'nitpicker-guards-'));
  roots.push(base);
  const module = path.join(base, 'project/modules/a');
  const reportRoot = path.join(module, 'target/nitpicker');
  mkdirSync(reportRoot, { recursive: true });
  for (const file of PAIRS.flat()) {
    const written = path.join(module, file);
    mkdirSync(path.dirname(written), { recursive: true });
    writeFileSync(written, `class ${path.basename(file, '.java')} {\n${SHARED}\n}\n`);
  }
  const duplications = PAIRS.map((files) => {
    const sides = files.map(
      (file) => `<file path="${path.join(module, file)}" line="2" endline="13"/>`,
    );
    return `<duplication lines="12" tokens="120">${sides.join('')}</duplication>`;
  });
  writeFileSync(path.join(reportRoot, 'cpd.xml'), `<pmd-cpd>${duplications.join('')}</pmd-cpd>`);
  return { module, reportRoot };
}

describe('readGuardFindings', () => {
  it.each([{}, { testSourceRoots: ['src/test/java'] }])(
    'keeps findings in sibling modules and drops those outside the project, with manifest %j',
    (manifest) => {
      const { module, reportRoot } = moduleWithClones();

      const findings = readGuardFindings({
        reportRoot,
        projectRoot: module,
        manifest: { sourceRoots: ['src/main/java'], ...manifest },
        module: { moduleDir: module, modulePath: 'modules/a' },
        locate: () => undefined,
      });

      expect(findings.map((finding) => finding.path)).toEqual(['../b/src/main/java/B.java']);
    },
  );
});
