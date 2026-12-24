import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { temporaryProjectMaker } from '../../core/test-support/temporary-roots.mts';
import { isUnder, keepCleanCommand, readAreas } from './keep-clean.mts';

const project = temporaryProjectMaker('keep-clean-');

const AREAS = {
  pendingRules: ['package-cycle'],
  notYetClean: ['core/'],
  coverageClean: ['shared/'],
};

function finding(tool: string, file: string, classification = 'enforceable') {
  return { tool, rule: 'r', path: file, classification };
}

function checked(
  findings: readonly unknown[],
  {
    toolErrors = [],
    report = '',
    testResults = true,
  }: {
    readonly toolErrors?: readonly unknown[];
    readonly report?: string;
    readonly testResults?: boolean;
  } = {},
) {
  const root = project({
    'report.txt': report,
    'findings.json': JSON.stringify(findings),
    'tool-errors.json': JSON.stringify(toolErrors),
    'areas.json': JSON.stringify(AREAS),
  });
  const write = vi.fn<(text: string) => void>();
  const run = { stderr: { write }, testResults };
  const code = keepCleanCommand([root, path.join(root, 'areas.json')], run);
  return { code, write };
}

describe('keeping cleaned areas clean', () => {
  it.each([
    ['scripts/a.mts', 'scripts/', true],
    ['core/a.mts', 'scripts/', false],
    ['package.json', '*', true],
    ['core/a.mts', '*', false],
    ['core/a.mts', 'core/*', true],
    ['core/b/a.mts', 'core/*', false],
    ['shared/a.mts', 'core/*', false],
    ['core/a.mts', 'core/a.mts', true],
  ])('places %s under %s: %s', (file, area, under) => {
    expect(isUnder(file, area)).toBe(under);
  });

  it('passes findings outside the clean areas and ones that only describe', () => {
    const { code, write } = checked([
      finding('eslint-lint', 'core/a.mts'),
      { ...finding('structure', 'scripts/a.mts'), rule: 'package-cycle' },
      finding('coupling', 'scripts/a.mts', 'descriptive'),
      finding('coverage', 'scripts/a.mts'),
    ]);

    expect(code).toBe(0);
    expect(write).not.toHaveBeenCalled();
  });

  it('fails on a finding under an area that is clean for its kind', () => {
    const { code, write } = checked([
      finding('eslint-lint', 'scripts/a.mts'),
      finding('crap', 'shared/b.mts'),
    ]);

    expect(code).toBe(1);
    expect(write).toHaveBeenCalledExactlyOnceWith(
      expect.stringContaining('scripts/a.mts: eslint-lint/r\nshared/b.mts: crap/r\n'),
    );
  });

  it('fails when an analyzer did not finish, whatever it found', () => {
    const { code, write } = checked([], {
      toolErrors: [{ tool: 'structure', message: 'timed out' }],
    });

    expect(code).toBe(1);
    expect(write).toHaveBeenCalledExactlyOnceWith(
      expect.stringContaining('structure did not finish: timed out'),
    );
  });

  it('fails on what was not checked: a crashed rule, a skipped step or missing results', () => {
    const skipped = 'structure (head): Metrics did not run: no engine.';
    const crash = { ...finding('eslint-lint', '.', 'descriptive'), rule: 'rule-crashed' };

    const { code, write } = checked([{ ...crash, message: 'x crashed' }], {
      report: `scripts/a: did not run: kept\n\nNotes:\n${skipped}\ntests (head): fine\n`,
      testResults: false,
    });

    expect(code).toBe(1);
    expect(write).toHaveBeenCalledExactlyOnceWith(
      `Areas that were clean have findings again:\ncoverage and CRAP did not run: there are no test results\n${skipped}\nx crashed\n`,
    );
  });

  it('asks for the report folder and reads only lists of areas', () => {
    expect(() => keepCleanCommand([], { stderr: process.stderr, testResults: true })).toThrow(
      'Name the report folder',
    );
    expect(() => readAreas({ pendingRules: [1] })).toThrow('pendingRules');
  });

  it('reads the committed list of clean areas', () => {
    const empty = project({ 'findings.json': '[]', 'tool-errors.json': '[]', 'report.txt': '' });

    expect(keepCleanCommand([empty], { stderr: process.stderr, testResults: true })).toBe(0);
  });
});
