import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { lint } from './go-lint.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { createGoContext } from '../go-steps.mts';
import { lintFindings } from '../typed/go-run-readers.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-go-lint-'));
const projectRoot = path.join(root, 'project');
const reportRoot = path.join(root, 'reports');

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function findingsFor(entries: readonly object[]) {
  mkdirSync(path.join(projectRoot, 'util'), { recursive: true });
  mkdirSync(reportRoot, { recursive: true });
  writeFileSync(path.join(projectRoot, 'util', 'clamp.go'), 'package util\n\nfunc Clamp() {}\n');
  writeFileSync(
    path.join(reportRoot, 'lint.json'),
    JSON.stringify({ findings: entries, errors: [] }),
  );
  return lintFindings({ projectRoot, reportRoot }).map(({ rule, path: file, location }) => ({
    rule,
    file,
    line: fieldOf(location, 'line'),
  }));
}

function entry(tool: string, rule: string, line: number) {
  return {
    tool,
    rule,
    file: path.join(projectRoot, 'util', 'clamp.go'),
    line,
    column: 1,
    message: 'm',
  };
}

describe('lint findings on a package', () => {
  it('puts a package-name finding on the folder and keeps a line finding on its line', () => {
    expect(
      findingsFor([entry('go-rules', 'generic-package-name', 1), entry('staticcheck', 'S1003', 3)]),
    ).toEqual([
      { rule: 'generic-package-name', file: 'util', line: 1 },
      { rule: 'S1003', file: 'util/clamp.go', line: 3 },
    ]);
  });
});

describe('lint findings of the unused option rule', () => {
  const unused = (published: boolean) => ({
    ...entry('go-rules', 'unused-option', 3),
    message: JSON.stringify({ name: 'retries', published }),
  });

  it.each([
    ['a published package', true],
    ['a private package', false],
  ])('keeps the line of an option of %s', (_case, published) => {
    expect(findingsFor([unused(published)])).toEqual([
      { rule: 'unused-option', file: 'util/clamp.go', line: 3 },
    ]);
  });

  it('leaves out a finding outside the project', () => {
    const outside = { ...entry('staticcheck', 'S1003', 3), file: path.join(root, 'other.go') };
    expect(findingsFor([outside, { message: 'not a finding' }])).toEqual([]);
  });
});

describe('running the lint program', () => {
  function lintWith(result: { status: number; stdout?: string }) {
    const reports = mkdtempSync(path.join(root, 'run-'));
    lint(
      createGoContext({
        projectRoot: root,
        reportRoot: reports,
        environment: { XDG_CACHE_HOME: path.join(root, 'cache') },
        spawn: (_program, args) => (args.includes('./...') ? result : { status: 0, stdout: '' }),
      }),
    );
    return readFileSync(path.join(reports, 'lint.json'), 'utf8');
  }

  it('keeps the report it printed', () => {
    expect(lintWith({ status: 0, stdout: '{"findings":[]}' })).toBe('{"findings":[]}');
  });

  it.each([
    ['exits with an error', { status: 1, stdout: '{}' }],
    ['prints no report', { status: 0 }],
  ])('fails when it %s', (_case, result) => {
    expect(() => lintWith(result)).toThrow(`exited ${String(result.status)}`);
  });
});
