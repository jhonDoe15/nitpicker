import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { fieldOf, listOf, parseJson, textOf } from '../../../shared/values/readers.mts';
import { main, runProof, setupOf } from '../proof.mts';
import { executable, repository } from './repository.mts';

const repo = repository();
const before = repo.commit({ 'src/A.java': 'class A {\n  int a = BUG; // TODO\n}\n' });
const fixed = repo.commit({ 'src/A.java': 'class A {\n  int a = 1;\n}\n' });

afterAll(() => {
  repo.remove();
});

afterEach(() => {
  vi.unstubAllEnvs();
});

function proofFolder(name: string): string {
  const folder = path.join(repo.root, name);
  mkdirSync(folder, { recursive: true });
  const fix = {
    name: 'one',
    kind: 'fix',
    repo: repo.url,
    commit: before,
    fixed,
    files: ['src'],
    at: [{ file: 'src/A.java', lines: [2, 2] }],
  };
  writeFileSync(
    path.join(folder, 'proof.json'),
    JSON.stringify({ language: 'java', rules: ['bug'], cases: [fix] }),
  );
  return folder;
}

function judge(folder: string, verdicts: Readonly<Record<string, string>>): void {
  const evidence = parseJson(readFileSync(path.join(folder, 'evidence.json'), 'utf8'));
  const [one] = listOf(fieldOf(evidence, 'cases'));
  const judgements = Object.entries(verdicts).flatMap(([list, verdict]) =>
    listOf(fieldOf(one, list)).map((found) => [
      textOf(fieldOf(found, 'key')),
      { verdict, reason: 'seen' },
    ]),
  );
  writeFileSync(
    path.join(folder, 'judgements.json'),
    JSON.stringify(Object.fromEntries(judgements)),
  );
}

function statusOf(folder: string): unknown {
  return fieldOf(parseJson(readFileSync(path.join(folder, 'evidence.json'), 'utf8')), 'status');
}

describe('rule proof', () => {
  it('supports a rule only after its findings are judged', () => {
    const folder = proofFolder('judged');
    expect(runProof(repo.setup(), 'run', folder)).toBe(0);
    expect(statusOf(folder)).toBe('not-supported');

    judge(folder, { findings: 'true', today: 'unrelated' });
    runProof(repo.setup(), 'run', folder);

    expect(statusOf(folder)).toBe('supported');
    expect(runProof(repo.setup(), 'check', folder)).toBe(0);
  });

  it('writes the same bytes on every run and reports a change', () => {
    const folder = proofFolder('stable');
    runProof(repo.setup(), 'run', folder);
    const first = readFileSync(path.join(folder, 'evidence.json'), 'utf8');
    runProof(repo.setup(), 'run', folder);
    expect(readFileSync(path.join(folder, 'evidence.json'), 'utf8')).toBe(first);

    writeFileSync(path.join(folder, 'evidence.json'), '{"cases": []}');
    const printed: string[] = [];

    expect(runProof(repo.setup(printed), 'check', folder)).toBe(1);
    expect(printed.at(-1)).toMatch(
      /^evidence\.json differs from this run\n(?:one: new [0-9a-f]{12} bug src\/A\.java:2\n)+$/u,
    );
  });

  it('lists what is left to judge', () => {
    const printed: string[] = [];
    runProof(repo.setup(printed), 'pending', proofFolder('pending'));
    const own = '[0-9a-f]{12} \\[true\\|false\\|debatable\\] one src/A\\.java:2 bug: bug here';
    const other = '[0-9a-f]{12} \\[same\\|unrelated\\] one src/A\\.java:2 todo: todo here';
    expect(printed.join('')).toMatch(new RegExp(`^${own}\n${other}\n$`, 'u'));
  });

  it('says so when there is no evidence to check', () => {
    const printed: string[] = [];

    expect(runProof(repo.setup(printed), 'check', proofFolder('unwritten'))).toBe(1);
    expect(printed.at(-1)).toBe('evidence.json differs from this run\nthere is no evidence.json\n');
  });

  it('counts the instructions of every case', () => {
    const valgrind = executable(repo.root, 'valgrind', "#!/bin/sh\necho 'Collected : 77' >&2\n");
    vi.stubEnv('VALGRIND', valgrind);
    const printed: string[] = [];

    expect(runProof(repo.setup(printed), 'cost', proofFolder('counted'))).toBe(0);
    expect(printed).toEqual(['one: 77 instructions on 1 files\n']);
  });

  it.each([
    ['a folder', 'local', path.join(repo.root, 'local')],
    ['the name of a committed proof', 'evals/rule-proof/named', 'named'],
  ])('takes %s', (_name, folder, argument) => {
    proofFolder(folder);
    const write = vi.spyOn(process.stdout, 'write').mockReturnValue(true);
    const tools = [
      '--engine',
      path.join(repo.root, 'engine'),
      '--cache',
      path.join(repo.root, 'cache'),
    ];

    expect(main(['run', argument, ...tools], repo.root)).toBe(0);
    write.mockRestore();
    expect(statusOf(path.join(repo.root, folder))).toBe('not-supported');
  });

  it('refuses an unknown verb', () => {
    expect(main(['prove', 'x'], repo.root)).toBe(2);
  });
});

describe('the tools a proof uses', () => {
  it('takes the engine from the environment and falls back to the release build', () => {
    vi.stubEnv('NITPICKER_ENGINE', '/built/engine');
    expect(setupOf('/root', undefined, undefined).engine.binary).toBe(
      path.resolve('/built/engine'),
    );
    vi.stubEnv('NITPICKER_ENGINE', '');
    expect(setupOf('/root', undefined, undefined).engine.binary).toBe(
      path.resolve('/root/engine/target/release/nitpicker-engine'),
    );
  });

  it('takes javac from the chosen Java, or from the path', () => {
    vi.stubEnv('JAVA_HOME', '/jdk');
    expect(setupOf('/root', undefined, undefined).engine.javac).toBe(path.join('/jdk/bin/javac'));
    vi.stubEnv('JAVA_HOME', '');
    expect(setupOf('/root', undefined, undefined).engine.javac).toBe('javac');
  });
});
