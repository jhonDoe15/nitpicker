import { chmodSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../git/test-support/git-repository.mts';
import { engineIdentity } from './engine-identity.mts';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';

const fixtures = useGitFixtures();

function engine(script: string, file?: string): string {
  const binary =
    file ?? path.join(fixtures.temporaryRoot('nitpicker-engine-identity-'), 'nitpicker-engine');
  writeFileSync(binary, `#!/bin/sh\n${script}\n`);
  chmodSync(binary, 0o755);
  return binary;
}

const identityOf = (binary: string): string => engineIdentity({ NITPICKER_ENGINE: binary });

describe('engine identity', () => {
  it('says that there is no engine', () => {
    expect(identityOf('off')).toBe('no-engine');
  });

  it.skipIf(findEngine({}) === undefined)('gets a build id from the built engine', () => {
    expect(engineIdentity({})).toMatch(/^engine-build:[0-9a-f]{64}$/u);
  });

  it.skipIf(process.platform === 'win32')('follows the build id across rebuilds', () => {
    const first = 'a'.repeat(64);
    const binary = engine(`echo ${first}`);
    expect(identityOf(binary)).toBe(`engine-build:${first}`);
    expect(identityOf(engine(`echo ${first}`))).toBe(`engine-build:${first}`);

    engine(`echo ${'b'.repeat(64)} # rebuilt`, binary);
    expect(identityOf(binary)).toBe(`engine-build:${'b'.repeat(64)}`);
  });

  it.skipIf(process.platform === 'win32').each(['exit 1', 'echo help'])(
    'keys a binary that gives no build id (%s) by its file',
    (script) => {
      const binary = engine(script);
      const before = identityOf(binary);
      expect(before).toMatch(/^engine-file:\[.+\]$/u);
      expect(identityOf(binary)).toBe(before);

      utimesSync(binary, new Date(0), new Date(0));
      expect(identityOf(binary)).not.toBe(before);
    },
  );
});
