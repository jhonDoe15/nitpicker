import { existsSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { judgementsOf, proofOf, readProof } from '../manifest.mts';

const PROOFS = path.resolve(import.meta.dirname, '../../../evals/rule-proof');
const FOLDERS = readdirSync(PROOFS, { withFileTypes: true })
  .filter((entry) => entry.isDirectory())
  .map((entry) => entry.name);

const CASE = {
  name: 'one',
  kind: 'sample',
  repo: 'https://example.invalid/r',
  commit: 'a'.repeat(40),
  files: ['src'],
};

function proof(change: Readonly<Record<string, unknown>>): () => unknown {
  const value = { language: 'java', rules: ['R'], cases: [{ ...CASE, ...change }] };
  return () => proofOf(JSON.stringify(value), '/proofs/r');
}

describe('proof manifest', () => {
  it('reads a sample case', () => {
    expect(proof({})).not.toThrow();
  });

  it.each([
    [{ files: ['../x'] }, 'not a path inside'],
    [{ files: ['-x'] }, 'not a path inside'],
    [{ files: [':(top)'] }, 'not a path inside'],
    [{ commit: 'main' }, '40 hex'],
    [{ repo: 'ssh://host/r' }, 'https'],
    [{ commit: undefined }, 'commit must be 40 hex'],
    [{ kind: 'bench' }, 'kind must be one of fix, sample, seeded, not bench'],
    [{ at: [{ file: 'a', lines: [] }] }, 'at.lines'],
    [{ at: [{ file: 'a', lines: [3] }] }, 'at.lines'],
    [{ at: [{ file: 'a', lines: ['x', 'y'] }] }, 'at.lines'],
    [{ at: [{ file: 'a', lines: [2, 1] }] }, 'at.lines'],
    [{ kind: 'fix', at: [{ file: 'a', lines: [1, 2] }] }, 'fixed commit'],
    [{ kind: 'seeded', at: [{ file: 'a', lines: [1, 2] }] }, 'patch'],
    [{ kind: 'seeded' }, 'needs at'],
    [{ classpath: [{ url: 'https://x/a.jar', sha256: 'short' }] }, 'sha256'],
    [{ packages: [{ name: '../x', url: 'https://x/a.tgz' }] }, 'not a package name'],
    [{ paths: { '@/*': ['../*'] } }, 'not a path inside'],
  ])('refuses %o', (change, message) => {
    expect(proof(change)).toThrow(message);
  });

  it('takes types for the engine rules of TypeScript only', () => {
    const value = { language: 'java', types: true, rules: ['R'], cases: [CASE] };
    expect(() => proofOf(JSON.stringify(value), '/proofs/r')).toThrow('types is for');
  });

  it.each([
    { packages: [{ name: 'x', url: 'https://x/a.tgz', sha256: 'a'.repeat(64) }] },
    { paths: { '@/*': ['src/*'] } },
  ])('refuses %o without types', (change) => {
    expect(proof(change)).toThrow('packages and paths need types');
  });

  it('wants a reason for every judgement', () => {
    expect(() => judgementsOf('{"k": {"verdict": "true"}}')).toThrow('no reason');
  });
});

describe('committed rule proofs', () => {
  it.each(FOLDERS)('%s reads', (name) => {
    const folder = `${PROOFS}${path.sep}${name}`;
    const judgements = `${folder}${path.sep}judgements.json`;
    expect(readProof(folder).id).toBe(name);
    expect(() =>
      existsSync(judgements) ? judgementsOf(readFileSync(judgements, 'utf8')) : {},
    ).not.toThrow();
  });
});
