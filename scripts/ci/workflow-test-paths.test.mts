import { existsSync, globSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';

const ROOT = path.resolve(import.meta.dirname, '../..');
const TEST_RUN = /\bvitest run(?<words>(?:\s+[\w./=-]+)*)/gu;
const TEST_PATH = /^(?:core|engine|languages|scripts|shared)\//u;

function testPaths(commands: string): string[] {
  return [...commands.matchAll(TEST_RUN)]
    .flatMap(({ groups }) => (groups?.['words'] ?? '').split(/\s+/u))
    .filter((word) => TEST_PATH.test(word));
}

describe('the test paths that the workflows and package scripts run', () => {
  it('all exist, so a moved test takes its step along', () => {
    const files = ['package.json', ...globSync('.github/workflows/*.yml', { cwd: ROOT })];
    const named = files.flatMap((file) => testPaths(readFileSync(path.join(ROOT, file), 'utf8')));

    expect(named).toContain('shared/logic/decide.test.mts');
    expect(named).toContain(
      'languages/typescript/preset/unused-api/integration/test-only-exports.test.mts',
    );
    expect(named).toContain('core/installed.test.mts');
    expect(named.filter((name) => !existsSync(path.join(ROOT, name)))).toEqual([]);
  });
});
