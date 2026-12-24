import { executable } from '../repository.mts';
import type { Engine } from '../../calls.mts';
import { proofOf, type Proof } from '../../manifest.mts';

const SHA_LENGTH = 40;

export type Shape = Readonly<Record<string, unknown>>;
type Tools = {
  readonly engine: string;
  readonly javac: string;
  readonly valgrind: string;
  readonly environment: Engine['environment'];
};

export function sampleProof(changes: Shape = {}): Proof {
  const value = {
    language: 'java',
    rules: ['bug'],
    cases: [
      {
        name: 'one',
        kind: 'sample',
        repo: 'https://example.invalid/r',
        commit: 'a'.repeat(SHA_LENGTH),
        files: ['src'],
      },
    ],
    ...changes,
  };
  return proofOf(JSON.stringify(value), '/proofs/r');
}

export function engineIn(folder: string, tools: Tools): Engine {
  return {
    binary: executable(folder, 'engine', tools.engine),
    xpathRules: 'all.json',
    root: folder,
    gate: 'cli.mts',
    javac: executable(folder, 'javac', tools.javac),
    valgrind: executable(folder, 'valgrind', tools.valgrind),
    compiler: undefined,
    environment: tools.environment,
  };
}
