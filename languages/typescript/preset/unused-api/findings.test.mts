import { describe, expect, it } from 'vitest';
import { registryDataFindings } from './findings.mts';
import type { RegistryData, TargetData } from './engine/registry-data.mts';
import type { FileInfo, Reference } from './typed/context-types.mts';

const FILE: FileInfo = {
  path: 'src/a.ts',
  package: undefined,
  packageDir: undefined,
  role: 'production',
  insideProject: true,
};
const CALL: Reference = {
  kind: 'call',
  passes: undefined,
  role: 'production',
  packageDir: undefined,
};

function target(fileName: string): TargetData {
  return {
    name: 'run',
    kind: 'function',
    package: undefined,
    members: [{ name: 'retries', fileName, line: 1, unread: false }],
    refs: [CALL],
  };
}

function identities(registry: RegistryData): string[] {
  return registryDataFindings(registry, {
    owned: new Map([['/a.ts', FILE]]),
    analyzerName: 'structure',
    isExcepted: () => false,
  }).map(({ identity }) => identity);
}

describe('findings over collected targets', () => {
  it('numbers a second target with the same symbol in the same file', () => {
    expect(identities({ targets: [target('/a.ts'), target('/a.ts')], cloned: [] })).toEqual([
      'run.retries',
      'run.retries#2',
    ]);
  });

  it('refuses a member declared in a file the analysis does not own', () => {
    expect(() => identities({ targets: [target('/other.ts')], cloned: [] })).toThrow(
      new TypeError('Unowned declaration of run.retries'),
    );
  });
});
