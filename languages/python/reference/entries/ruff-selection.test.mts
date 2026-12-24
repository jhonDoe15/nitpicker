import { chmodSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { installedRuffRules, isPresetRule, withSelectedNewerRules } from '../ruff-selection.mts';
import type { RuffRule } from '../typed/ruff-rule-views.mts';

const projectWith = useTempProjects('nitpicker-python-ruff-selection-');

function fakeRuff(rules: unknown, { versionStatus = 0, ruleStatus = 0 } = {}): string {
  const root = projectWith({ 'rules.json': JSON.stringify(rules) });
  const ruff = path.join(root, 'ruff');
  writeFileSync(
    ruff,
    [
      '#!/bin/sh',
      `if [ "$1" = "--version" ]; then echo "ruff 1.2.3"; exit ${String(versionStatus)}; fi`,
      `cat "$(dirname "$0")/rules.json"; exit ${String(ruleStatus)}`,
      '',
    ].join('\n'),
  );
  chmodSync(ruff, 0o755);
  return ruff;
}

const raw = (code: string, extra: object = {}) => ({
  code,
  name: code.toLowerCase(),
  linter: 'demo',
  summary: code,
  ...extra,
});

const explanation = [
  '## What it does',
  'Finds [a thing].',
  '',
  '## Why is this bad?',
  'First.',
  '',
  '```python',
  'skipped()',
  '```',
  '',
  'Second.',
  '',
  'Third.',
  '',
  '## Example',
  'Use instead:',
  '',
  '```python',
  'good()',
  '```',
  '',
].join('\n');

const safety = (text: string) => `## Fix safety\n${text}\n`;

describe.skipIf(process.platform === 'win32')('installedRuffRules', () => {
  it('keeps the selected stable rules, sorted, with what their explanation says', () => {
    const ruff = fakeRuff([
      raw('F841', { fix: 'Fix is not available.', explanation }),
      raw('F401', { fix: 'Fix is always available.' }),
      raw('F999', { preview: true }),
      raw('ZZZ001'),
    ]);

    expect(installedRuffRules(ruff)).toEqual({
      version: '1.2.3',
      rules: [
        { code: 'F401', name: 'f401', linter: 'demo', summary: 'F401', safeFix: true },
        {
          code: 'F841',
          name: 'f841',
          linter: 'demo',
          summary: 'F841',
          whatItDoes: 'Finds a thing.',
          why: 'First. Second.',
          useInstead: 'good()',
        },
      ],
    });
  });

  it.each([
    ['the fix is safe', safety('This fix is safe.'), true],
    ['the fix is unsafe', safety('This fix is unsafe.'), undefined],
    ['the fix is display-only', safety('The safe fix is display-only.'), undefined],
    ['the safety text says neither', safety('Comments may be lost.'), undefined],
    ['the safety section is empty', '## Fix safety\n\n## Example\nx', undefined],
  ])('marks a safe fix when %s', (_case, text, expected) => {
    const ruff = fakeRuff([raw('F401', { explanation: text })]);

    expect(installedRuffRules(ruff)?.rules.map(({ safeFix }) => safeFix)).toEqual([expected]);
  });

  it.each([
    ['the version cannot be read', { versionStatus: 1 }],
    ['the rules cannot be listed', { ruleStatus: 1 }],
  ])('reports nothing when %s', (_case, statuses) => {
    expect(installedRuffRules(fakeRuff([], statuses))).toBeUndefined();
  });
});

describe('isPresetRule', () => {
  it('rejects a text that is not a rule code and an ignored code', () => {
    expect(['not-a-code', 'B008', 'F401'].map(isPresetRule)).toEqual([false, false, true]);
  });
});

describe('withSelectedNewerRules', () => {
  const rule = (code: string): RuffRule => ({ code, name: code, linter: 'demo', summary: code });

  it('keeps the rules selected by name that only the previous snapshot knew', () => {
    const merged = withSelectedNewerRules(
      { version: '1', rules: [rule('F401'), rule('DTZ001')] },
      { version: '2', rules: [rule('DTZ901'), rule('DTZ001'), rule('F999')] },
    );

    expect(merged).toEqual({
      version: '1',
      rules: [rule('DTZ001'), rule('DTZ901'), rule('F401')],
    });
  });
});
