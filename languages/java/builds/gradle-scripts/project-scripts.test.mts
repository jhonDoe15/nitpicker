import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { expect, it } from 'vitest';

const GRADLE_DIRECTORY = path.resolve(import.meta.dirname, '../../gradle');
const APPLIED_TO_A_PROJECT = /project\.apply\(\s*from:\s*(?<script>.*)\)\s*$/gmu;
const LEFT_TO_FULL_RUNS_AND_KOTLIN = /(?:initScriptDir|shared\.initScriptDir), '(?:pit|kotlin)\//u;

it('loads no script anew for every Java project of a quick run', () => {
  const applied = readdirSync(GRADLE_DIRECTORY, { recursive: true, encoding: 'utf8' })
    .filter((file) => file.endsWith('.gradle'))
    .flatMap((file) => [
      ...readFileSync(path.join(GRADLE_DIRECTORY, file), 'utf8').matchAll(APPLIED_TO_A_PROJECT),
    ])
    .map((match) => match.groups?.['script'] ?? '');

  expect(applied.length).toBeGreaterThan(0);
  expect(applied.filter((script) => !LEFT_TO_FULL_RUNS_AND_KOTLIN.test(script))).toEqual([]);
});
