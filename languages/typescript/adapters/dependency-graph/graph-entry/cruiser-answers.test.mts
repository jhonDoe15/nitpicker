import { expect, it, onTestFinished } from 'vitest';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { cruiserAnswers } from '../engine-graph/cruiser-answers.mts';
import { cruiserAt } from '../cruiser/cruiser-source.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';

const cruiser = cruiserAt(path.join(PACKAGE_ROOT, 'node_modules', 'dependency-cruiser'));

function projectFolder(): string {
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-answers-'));
  onTestFinished(() => {
    rmSync(folder, { recursive: true });
  });
  return folder;
}

it('follows every script when the first name asked is a .js that stands for a .ts', async () => {
  const baseDir = projectFolder();
  writeFileSync(path.join(baseDir, 'b.ts'), '');
  writeFileSync(path.join(baseDir, 'c.mts'), '');
  const settings = {
    options: {},
    resolveOptions: {},
    transpileOptions: { tsConfig: undefined, babelConfig: undefined },
  };
  const { answer } = cruiserAnswers(settings, { baseDir }, cruiser);
  const named = (module: string) => ({ file: 'a.ts', dependency: { module, moduleSystem: 'es6' } });
  const answers = await answer([named('./b.js'), named('./c.mts')]);
  expect(
    answers.map((found) => [fieldOf(found, 'resolved'), fieldOf(found, 'followable')]),
  ).toEqual([
    ['b.ts', true],
    ['c.mts', true],
  ]);
});

it('resolves the aliases of each project in one process from its own tsconfig', async () => {
  const resolved: unknown[] = [];
  for (const name of ['first', 'second']) {
    const baseDir = projectFolder();
    const fileName = path.join(baseDir, 'tsconfig.json');
    mkdirSync(path.join(baseDir, name));
    writeFileSync(path.join(baseDir, name, 'shown.ts'), '');
    writeFileSync(
      fileName,
      JSON.stringify({ compilerOptions: { baseUrl: '.', paths: { '@own/*': [`./${name}/*`] } } }),
    );
    const settings = {
      options: {},
      resolveOptions: {},
      transpileOptions: { tsConfig: { options: { baseUrl: baseDir } }, babelConfig: undefined },
    };
    const options = { baseDir, tsConfig: { fileName } };
    const { answer } = cruiserAnswers(settings, options, cruiser);
    const dependency = { module: '@own/shown', moduleSystem: 'es6' };
    const [found] = await answer([{ file: 'a.ts', dependency }]);
    resolved.push(fieldOf(found, 'resolved'));
  }
  expect(resolved).toEqual(['first/shown.ts', 'second/shown.ts']);
});
