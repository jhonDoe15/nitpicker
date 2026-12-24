import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { createTemporaries, javaPlan, lint, writeFiles } from '../test-support/lint-project.mts';
import { engineLint, engineLintReason } from './engine-lint.mts';

const temporaries = createTemporaries();

const FIXTURES = path.resolve(
  import.meta.dirname,
  '../../../../../engine/tests/fixtures/javac-lint',
);
const BUILT =
  findEngine(process.env) !== undefined && engineLintReason(javaPlan(FIXTURES)) === undefined;

function headers(lines: readonly string[] | undefined): string[] {
  return (lines ?? []).filter((line) => line.includes(': warning: [')).sort();
}

describe.runIf(BUILT)('the lint compile with the engine', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
    temporaries.remove();
  });

  it('reports what javac alone reports but the casts the code needs, with javac only on the files the engine hands back', () => {
    const root = temporaries.directory();
    const sources = [
      ...['unchecked/u', 'defaults/d'].flatMap((folder) =>
        readdirSync(path.join(FIXTURES, folder)).map((name) => [folder, name]),
      ),
      ['raw/p', 'Places.java'],
      ['raw/p', 'ClassArguments.java'],
      ['names/n', 'NeededCasts.java'],
    ];
    writeFiles(
      root,
      Object.fromEntries(
        sources.map(([folder = '', name = '']) => [
          `src/main/java/${path.basename(folder)}/${name}`,
          readFileSync(path.join(FIXTURES, folder, name)),
        ]),
      ),
    );
    const plan = javaPlan(root, {
      compiler: { release: '17', source: undefined, target: undefined, args: [] },
    });
    const engine = { environment: process.env, log: () => undefined };
    const alone = lint(plan, undefined);
    const answer = engineLint(plan, plan.sources, engine);
    const both = lint(plan, undefined, engine);

    expect(alone.failure).toBeUndefined();
    const handed = answer?.handed ?? [];
    expect(handed.length > 0 && handed.length < plan.sources.length).toBe(true);
    const needed = [23, 24, 25, 26, 27].map(
      (line) => `n/NeededCasts.java:${String(line)}: warning: [cast]`,
    );
    const wanted = headers(alone.report).filter(
      (line) => !needed.some((start) => line.includes(start)),
    );
    expect(headers(alone.report)).toHaveLength(wanted.length + needed.length);
    expect(headers(both.report)).toEqual(wanted);
  });
});
