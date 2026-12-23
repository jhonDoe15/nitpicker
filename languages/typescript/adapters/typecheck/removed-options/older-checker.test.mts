import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseJson } from '../../../../../shared/values/readers.mts';
import { acceptDeprecatedOptions, checksWithNewerTypeScript } from './older-checker.mts';

function projectOn(version: string | undefined): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker checker-'));
  writeFileSync(path.join(root, 'package.json'), '{}');
  if (version !== undefined) {
    const installed = path.join(root, 'node_modules/typescript');
    mkdirSync(path.join(installed, 'lib'), { recursive: true });
    writeFileSync(
      path.join(installed, 'package.json'),
      JSON.stringify({ version, main: 'lib/typescript.js' }),
    );
    writeFileSync(path.join(installed, 'lib/typescript.js'), '');
  }
  return root;
}

describe('the mutation checker of a project on an older TypeScript', () => {
  it('runs on a newer TypeScript only below 5.7 and only where nitpicker can redirect', () => {
    expect(checksWithNewerTypeScript(projectOn('5.6.3'), true)).toBe(true);
    expect(checksWithNewerTypeScript(projectOn('5.6.3'), false)).toBe(false);
    expect(checksWithNewerTypeScript(projectOn('5.7.3'), true)).toBe(false);
    expect(checksWithNewerTypeScript(projectOn(undefined), true)).toBe(false);
  });

  it('keeps the config and accepts the options the newer TypeScript deprecates', async () => {
    const file = path.join(projectOn(undefined), 'tsconfig.json');
    writeFileSync(file, '{ // kept\n "extends": "./a", "compilerOptions": { "strict": true } }');

    await acceptDeprecatedOptions(file);

    expect(parseJson(readFileSync(file, 'utf8'))).toEqual({
      extends: './a',
      compilerOptions: { strict: true, ignoreDeprecations: '6.0' },
    });
  });
});
