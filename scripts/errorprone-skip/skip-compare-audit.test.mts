import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import type { EngineRun } from '../../shared/engine/engine-run.mts';
import { useTempProjects } from '../../shared/test-support/temp-projects.mts';
import { auditStep } from './skip-compare-audit.mts';

const projectWith = useTempProjects('nitpicker-skip-audit-');
const ENGINE = { NITPICKER_ENGINE: process.execPath };
const OK: EngineRun = { status: 0, stdout: '', stderr: '' };
const COUNTS = { compared: 3, matched: 3, differ: 0, unresolved: 0, unmatched: 0 };

function auditOf(argumentLines: readonly string[], environment = ENGINE) {
  const root = projectWith({ 'main.args': argumentLines.join('\n') });
  const seen: string[][] = [];
  const audit = auditStep('/jdk', environment, (args) => {
    seen.push([...args]);
    writeFileSync(args[args.indexOf('--out') + 1] ?? '', JSON.stringify({ callAudit: COUNTS }));
    return OK;
  });
  const result = audit?.(root, path.join(root, 'main.args'));
  return { root, seen, result };
}

describe('auditStep', () => {
  it.each([
    ['without an engine', ['--own-classes=/o', '--sources', 'A.java'], { NITPICKER_ENGINE: 'off' }],
    ['without own classes', ['--release=17', '--sources', 'A.java'], ENGINE],
    ['without sources', ['--own-classes=/o', '--release=17'], ENGINE],
  ])('audits nothing %s', (_name, lines, environment) => {
    const { seen, result } = auditOf(lines, environment);

    expect(seen).toEqual([]);
    expect(result).toBeUndefined();
  });

  it.each([
    ['without a module path', [], []],
    ['with a module path', ['--module-path', '/m'], ['--module-path']],
  ])('audits the own classes of the original arguments %s', (_name, modulePath, flag) => {
    const { root, seen, result } = auditOf([
      '--own-classes=/o',
      '--release=17',
      ...modulePath,
      '--sources',
      'A.java',
    ]);
    const base = path.join(root, 'audit');

    expect(seen).toEqual([
      [
        ...['--files', `${base}.engine-sources.txt`, '--classpath', `${base}.engine-classpath.txt`],
        ...(flag.length === 0 ? [] : [...flag, `${base}.engine-modulepath.txt`]),
        ...['--release', '17', '--jdk', '/jdk'],
        ...['--audit-calls', `${base}.own-classes.txt`, '--out', `${base}.json`],
      ],
    ]);
    expect(result).toEqual({ ...COUNTS, differing: [] });
  });
});
