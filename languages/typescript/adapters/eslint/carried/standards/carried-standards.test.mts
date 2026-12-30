import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { EslintOptions } from '../../arguments.mts';
import type { EslintFinding } from '../../typed/engine.mts';
import type { BesideLint, TakeBeside } from './beside-lint.mts';
import { withCarriedStandards } from './carried-standards.mts';

const CALL = ['--files', 'list.tsv'];
let folder = '';

beforeEach(() => {
  folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-carried-standards-'));
});
afterEach(() => {
  rmSync(folder, { recursive: true, force: true });
});

function optionsWith(standards: readonly string[] | undefined): EslintOptions {
  return {
    analyzerName: 'eslint-lint',
    projectRoot: '/project',
    policyRoot: '/policy',
    toolRoot: '/tool',
    timeoutMs: 1000,
    eslintCliPath: undefined,
    liveProjectRoot: '/live',
    configRelativePath: 'eslint.config.mjs',
    patterns: [],
    policyFiles: [],
    environment: {},
    standards,
  };
}

function carrying(standards: readonly string[] | undefined) {
  return { options: optionsWith(standards), inherited: {} };
}

function finding(tool: string, message: string): EslintFinding {
  return {
    tool,
    rule: 'r',
    path: 'a.ts',
    identity: message,
    message,
    classification: 'enforceable',
  };
}

async function asking(standards: readonly string[], beside: BesideLint): Promise<EslintFinding[]> {
  const isAnswered = await beside.answered(CALL, path.join(folder, 'out.json'));
  return [finding('coding-standards', JSON.stringify([standards, isAnswered]))];
}

function lintTaking(writes: boolean) {
  const taken: (readonly string[] | undefined)[] = [];
  async function lint(takeBeside?: TakeBeside): Promise<EslintFinding[]> {
    taken.push(await takeBeside?.());
    if (writes) {
      writeFileSync(path.join(folder, 'out.json'), '{}');
    }
    return [finding('eslint-lint', 'linted')];
  }
  return { lint, taken };
}

function messagesOf(findings: readonly EslintFinding[]): string[][] {
  return findings.map(({ tool, message }) => [tool, message]);
}

describe('the coding-standards check that a lint carries', () => {
  it('has its files linted by the engine call of the lint', async () => {
    const { lint, taken } = lintTaking(true);

    const findings = await withCarriedStandards(carrying(['--kind', 'x']), lint, asking);

    expect(taken).toEqual([CALL]);
    expect(messagesOf(findings)).toEqual([
      ['eslint-lint', 'linted'],
      ['coding-standards', '[["--kind","x"],true]'],
    ]);
  });

  it('asks the engine itself when no engine call of the lint answered', async () => {
    const withoutAnswer = await withCarriedStandards(carrying([]), lintTaking(false).lint, asking);
    const withoutCall = await withCarriedStandards(carrying([]), () => Promise.resolve([]), asking);

    expect([withoutAnswer.at(1)?.message, withoutCall.at(0)?.message]).toEqual([
      '[[],false]',
      '[[],false]',
    ]);
  });

  it('is not started for a lint that carries none', async () => {
    const { lint, taken } = lintTaking(false);

    const findings = await withCarriedStandards(carrying(undefined), lint, asking);

    expect([taken, findings.length]).toEqual([[undefined], 1]);
  });

  it('lets the lint go on when it has nothing to ask', async () => {
    const { lint, taken } = lintTaking(false);

    await withCarriedStandards(carrying([]), lint, () => Promise.resolve([]));

    expect(taken).toEqual([undefined]);
  });

  it('tells the check when the engine has its question', async () => {
    const told: string[] = [];

    await withCarriedStandards(
      carrying([]),
      async (takeBeside) => {
        await takeBeside?.();
        told.push('taken');
        return [];
      },
      async (standards, beside) => {
        const findings = asking(standards, beside);
        await beside.told;
        told.push('told');
        return findings;
      },
    );

    expect(told).toEqual(['taken', 'told']);
  });

  it('keeps the findings of the lint when the check failed, with the reason as a tool error', async () => {
    const { lint } = lintTaking(true);

    const findings = await withCarriedStandards(carrying([]), lint, () =>
      Promise.reject(new Error('no inventory')),
    );

    expect(findings.map(({ tool, classification }) => [tool, classification])).toEqual([
      ['eslint-lint', 'enforceable'],
      ['coding-standards', 'tool-error'],
    ]);
    expect(findings.at(1)?.message).toMatch(
      /^The coding-standards check that eslint-lint runs failed: no inventory[\s\S]*$/u,
    );
  });

  it('fails with the error of the lint', async () => {
    await expect(
      withCarriedStandards(carrying([]), () => Promise.reject(new Error('no config')), asking),
    ).rejects.toThrow('no config');
  });
});
