import path from 'node:path';
import { writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { attachFixes } from '../../../comparison/fixes/attach-fixes.mts';
import {
  unknownOnBaseOf,
  withoutHeadUnmeasured,
} from '../../../comparison/base-red/unknown-findings.mts';
import { pairedKeys } from '../../../comparison/positions/occurrences.mts';
import { baseMoves } from '../../../comparison/fingerprint.mts';
import {
  MUTATION_FAILED_PART_RULE,
  TESTS_FAILED_RULE,
} from '../../../../../shared/rules/finding-parts.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { temporaryRootMaker } from '../../../../test-support/temporary-roots.mts';

const temporaryRoot = temporaryRootMaker('nitpicker-fixes-');

const finding = (file: string, line = 1) => ({
  tool: 't',
  rule: 'r',
  path: file,
  identity: `${file}:${String(line)}`,
  message: 'm',
  classification: 'enforceable',
  location: { line },
});

const recipe = (file: string, edits: readonly unknown[]) => ({
  id: 'recipe',
  safety: 'safe',
  scope: 'file',
  rules: [{ tool: 't', rule: 'r' }],
  plan: () => ({ fixes: [{ finding: { tool: 't', rule: 'r', path: file, line: 1 }, edits }] }),
});

function project(): string {
  const root = temporaryRoot();
  writeFileSync(path.join(root, 'a.ts'), 'text');
  return root;
}

describe('attached fixes', () => {
  it('leaves findings as they are without a project', () => {
    const findings = [finding('a.ts')];

    expect(attachFixes(findings, undefined)).toBe(findings);
  });

  it('gives no fix for a finding outside the project', () => {
    const findings = [finding('../a.ts')];

    expect(attachFixes(findings, project(), [recipe('../a.ts', [])])).toStrictEqual(findings);
  });

  it('names only the recipe for a fix that edits another file', () => {
    const edits = [{ type: 'replace', path: 'b.ts' }];

    const [fixed] = attachFixes([finding('a.ts')], project(), [recipe('a.ts', edits)]);

    expect(fieldOf(fixed, 'fix')).toStrictEqual({ recipe: 'recipe', safety: 'safe' });
  });
});

describe('findings unknown on the base', () => {
  const failed = (rule: string, symbol: string) => ({
    ...finding('x.test.ts'),
    rule,
    symbol,
    classification: 'tool-error',
  });

  it('covers what either the failed tests or the failed mutation part leave unmeasured', () => {
    const unknown = unknownOnBaseOf({
      name: 'mutation',
      baseRun: {
        reports: new Map([
          ['mutation', { findings: [failed(MUTATION_FAILED_PART_RULE, 'mutated')] }],
        ]),
      },
      unknownFailures: [failed(TESTS_FAILED_RULE, 'tested')],
    });
    const covered = [
      { ...finding('tested/a.ts'), rule: 'line-coverage' },
      { ...finding('mutated/a.ts'), rule: 'mutant-survived' },
      { ...finding('mutated/a.ts'), rule: 'line-coverage' },
    ].map((candidate) => unknown?.(candidate));

    expect(covered).toStrictEqual([true, true, false]);
  });
});

describe('head findings of an analyzer that did not report', () => {
  it('are all kept as measured', () => {
    const findings = [finding('a.ts')];

    expect(
      withoutHeadUnmeasured(findings, { name: 'coverage', headRun: { reports: new Map() } }),
    ).toStrictEqual(findings);
  });
});

describe('very many findings away from their base lines', () => {
  it('pairs them in line order', () => {
    const count = 501;
    const at = (offset: number) =>
      Array.from({ length: count }, (_, index) => ({
        ...finding('a.ts', offset + index),
        identity: 'same',
      }));
    const headFindings = at(count * 2);

    const keys = pairedKeys({
      baseFindings: at(1),
      headFindings,
      moves: baseMoves(new Map()),
      touchedCode: undefined,
    });

    expect(keys.size).toBe(count);
  });
});
