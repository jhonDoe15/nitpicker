import { describe, expect, it } from 'vitest';
import { judgementsOf, proofOf } from '../manifest.mts';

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
    [{ kind: 'fix', at: [{ file: 'a', lines: [1, 2] }] }, 'fixed commit'],
    [{ kind: 'seeded', at: [{ file: 'a', lines: [1, 2] }] }, 'patch'],
    [{ kind: 'seeded' }, 'needs at'],
    [{ classpath: [{ url: 'https://x/a.jar', sha256: 'short' }] }, 'sha256'],
  ])('refuses %o', (change, message) => {
    expect(proof(change)).toThrow(message);
  });

  it('wants a reason for every judgement', () => {
    expect(() => judgementsOf('{"k": {"verdict": "true"}}')).toThrow('no reason');
  });
});
