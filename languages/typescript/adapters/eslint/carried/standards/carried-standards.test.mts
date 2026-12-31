import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { noteEngineFailure } from '../../../../../../shared/engine/notices/notice-scope.mts';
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
  return { options: optionsWith(standards), inherited: {}, unanswered: [] as string[] };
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

async function asking(standards: readonly string[], beside: BesideLint) {
  const isAnswered = await beside.answered(CALL, path.join(folder, 'out.json'));
  return { findings: [finding('coding-standards', JSON.stringify([standards, isAnswered]))] };
}

const TOOL_ERROR = { ...finding('coding-standards', 'failed'), classification: 'tool-error' };
const STEP = {
  tool: 'coding-standards',
  step: 'standards',
  label: 'Coding standards',
  unchecked: 'nothing was checked',
};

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

    await withCarriedStandards(carrying([]), lint, () => Promise.resolve({ findings: [] }));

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

  it.each([
    ['throws', () => Promise.reject(new Error('no inventory'))],
    ['has a tool error', () => Promise.resolve({ findings: [TOOL_ERROR] })],
    ['has a run note', () => Promise.resolve({ findings: [], runNotes: ['note'] })],
    [
      'saw the engine fail',
      () => {
        noteEngineFailure(STEP, 'broken');
        return Promise.resolve({ findings: [] });
      },
    ],
  ])('leaves a check that %s to a run of its own', async (_name, check) => {
    const run = carrying([]);

    const findings = await withCarriedStandards(run, lintTaking(true).lint, check);

    expect([messagesOf(findings), run.unanswered]).toEqual([
      [['eslint-lint', 'linted']],
      ['coding-standards'],
    ]);
  });

  it('fails with the error of the lint', async () => {
    await expect(
      withCarriedStandards(carrying([]), () => Promise.reject(new Error('no config')), asking),
    ).rejects.toThrow('no config');
  });
});
