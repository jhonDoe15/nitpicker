import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { GIT_TIMEOUT_MS } from '../../../shared/processes/deadlines.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../shared/values/readers.mts';
import { runProof } from '../proof.mts';
import { sha256 } from '../sources.mts';
import { repository } from '../tests/repository.mts';

const repo = repository();
const commit = repo.commit({ 'src/a.ts': 'export {};\n', 'src/schema.prisma': 'model A {}\n' });

afterAll(() => {
  repo.remove();
});

function pinnedPackage(name: string): Readonly<Record<string, string>> {
  const source = path.join(repo.root, 'package');
  const jars = path.join(repo.root, 'cache/jars');
  const archive = path.join(repo.root, 'lib.tgz');
  for (const folder of [source, jars]) {
    mkdirSync(folder, { recursive: true });
  }
  writeFileSync(path.join(source, 'index.d.ts'), 'declared\n');
  execFileSync('tar', ['-czf', archive, '-C', repo.root, 'package'], { timeout: GIT_TIMEOUT_MS });
  const digest = sha256(readFileSync(archive));
  renameSync(archive, path.join(jars, `${digest}.tgz`));
  return { name, url: 'https://example.invalid/lib.tgz', sha256: digest };
}

function typedProof(
  extra: Readonly<Record<string, unknown>> = {},
  change: Readonly<Record<string, unknown>> = {},
): string {
  const folder = path.join(repo.root, 'typed');
  mkdirSync(folder, { recursive: true });
  const one = {
    name: 'typed',
    kind: 'sample',
    repo: repo.url,
    commit,
    files: ['src'],
    packages: [pinnedPackage('@types/lib')],
    paths: { '@/*': ['src/*'] },
    ...change,
  };
  const value = {
    language: 'typescript',
    types: true,
    rules: ['typed-only'],
    cases: [one],
    ...extra,
  };
  writeFileSync(path.join(folder, 'proof.json'), JSON.stringify(value));
  return folder;
}

describe('a proof of a rule that needs types', () => {
  it('gives the engine a project with the pinned packages and the aliases', () => {
    const folder = typedProof();
    expect(runProof(repo.setup(), 'run', folder)).toBe(0);
    const evidence = parseJson(readFileSync(path.join(folder, 'evidence.json'), 'utf8'));
    const [found] = listOf(fieldOf(listOf(fieldOf(evidence, 'cases'))[0], 'findings'));
    expect(parseJson(textOf(fieldOf(found, 'message')))).toEqual({
      compiler: 'tsc',
      files: ['src/a.ts'],
      paths: { '@/*': ['./src/*'] },
      types: ['lib'],
      declared: 'declared',
    });
  });

  it('compares it with the gate, which gets neither the packages nor the project', () => {
    const at = [{ file: 'src/a.ts', lines: [1, 1] }];
    const folder = typedProof({ gate: ['outside'] }, { kind: 'fix', fixed: commit, at });
    expect(runProof(repo.setup(), 'run', folder)).toBe(0);
    const evidence = parseJson(readFileSync(path.join(folder, 'evidence.json'), 'utf8'));
    expect(fieldOf(evidence, 'comparedWith')).toBe(
      'every other engine rule that needs no types, and what the gate reports with outside',
    );
    expect(fieldOf(listOf(fieldOf(evidence, 'cases'))[0], 'today')).toEqual([]);
  });

  it('stops without a compiler', () => {
    const setup = repo.setup();
    const bare = { ...setup, engine: { ...setup.engine, compiler: undefined } };
    expect(() => runProof(bare, 'run', typedProof())).toThrow('TypeScript 7 compiler');
  });
});
