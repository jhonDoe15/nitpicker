import { expect, it, onTestFinished } from 'vitest';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { cruiserAnswers } from '../engine-graph/cruiser-answers.mts';
import { cruiserAt } from '../cruiser/cruiser-source.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';

it('follows every script when the first name asked is a .js that stands for a .ts', async () => {
  const baseDir = mkdtempSync(path.join(tmpdir(), 'nitpicker-answers-'));
  onTestFinished(() => {
    rmSync(baseDir, { recursive: true });
  });
  writeFileSync(path.join(baseDir, 'b.ts'), '');
  writeFileSync(path.join(baseDir, 'c.mts'), '');
  const settings = {
    options: {},
    resolveOptions: {},
    transpileOptions: { tsConfig: undefined, babelConfig: undefined },
  };
  const { answer } = cruiserAnswers(
    settings,
    { baseDir },
    cruiserAt(path.join(PACKAGE_ROOT, 'node_modules', 'dependency-cruiser')),
  );
  const named = (module: string) => ({ file: 'a.ts', dependency: { module, moduleSystem: 'es6' } });
  const answers = await answer([named('./b.js'), named('./c.mts')]);
  expect(
    answers.map((found) => [fieldOf(found, 'resolved'), fieldOf(found, 'followable')]),
  ).toEqual([
    ['b.ts', true],
    ['c.mts', true],
  ]);
});
