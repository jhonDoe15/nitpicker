import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { writeFileTree } from '../../../test-support/file-tree.mts';
import { calledFromGradle } from './gradle-called.mts';

const FILE = 'tools/effects.mts';
const CALL = "nodeCalls.run(new File(dir, '../tools/effects.mts'), 'submit', [])\n";

const base = mkdtempSync(path.join(tmpdir(), 'nitpicker-gradle-called-'));

afterAll(() => {
  rmSync(base, { recursive: true, force: true });
});

function calledIn(files: Readonly<Record<string, string>>) {
  const root = mkdtempSync(path.join(base, 'project-'));
  writeFileTree(root, files);
  return calledFromGradle(root);
}

function isCalled(script: string, finding: { rule?: string; symbol?: string | undefined } = {}) {
  const called = calledIn({ 'gradle/effects.gradle': script });
  return called({ rule: 'exports', path: FILE, symbol: 'submit', ...finding });
}

describe('an export that a Gradle script calls by name', () => {
  it.each([
    ['a path and a name in single quotes', CALL],
    ['double quotes', CALL.replaceAll("'", '"')],
    [
      'the bare file name',
      "def script = ['effects.mts'].collect { file(\"../tools/${it}\") }\ncalls.run(script[0], 'submit')\n",
    ],
  ])('is used, given by %s', (_form, script) => {
    expect(isCalled(script)).toBe(true);
  });

  it('is used in a Kotlin script and counts for a test-only export too', () => {
    const called = calledIn({
      'build.gradle.kts': 'run(file("tools/effects.mts"), "submit")\n',
    });
    expect(called({ rule: 'test-only-export', path: FILE, symbol: 'submit' })).toBe(true);
    expect(called({ rule: 'exports', path: FILE, symbol: 'other' })).toBe(false);
  });

  it.each([
    ['the script names another file', CALL.replace('effects.mts', 'side-effects.mts'), {}],
    ['the script does not name the export', CALL.replace("'submit'", "'submitAll'"), {}],
    ['the script names a file of another folder', CALL.replace('tools/', 'web/'), {}],
    ['the name is no argument after the file', `${CALL.replace('submit', 'x')}named('submit')`, {}],
    ['the call is in a block comment', `/*\n${CALL}*/\n`, {}],
    ['the call is commented out', `// ${CALL}`, {}],
    ['the finding is about a type', CALL, { rule: 'types' }],
    ['the finding names no export', CALL, { symbol: undefined }],
  ])('stays reported when %s', (_case, script, finding) => {
    expect(isCalled(script, finding)).toBe(false);
  });
});
