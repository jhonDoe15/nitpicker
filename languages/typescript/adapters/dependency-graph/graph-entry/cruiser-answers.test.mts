import { expect, it, onTestFinished } from 'vitest';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { cruiserAnswers } from '../engine-graph/cruiser-answers.mts';
import { cruiserCruise } from './cruise-steps.mts';
import { cruiserAt } from '../cruiser/cruiser-source.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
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
      JSON.stringify({
        compilerOptions: {
          types: [],
          lib: ['ES2022'],
          baseUrl: '.',
          paths: { '@own/*': [`./${name}/*`] },
        },
      }),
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

it('follows every script in a cruise of its own after a project that names only one ending', async () => {
  const transpileOptions = { tsConfig: {}, babelConfig: {} };
  const named = { baseDir: projectFolder(), enhancedResolveOptions: { extensions: ['.ts'] } };
  const settings = { options: {}, resolveOptions: {}, transpileOptions };
  await cruiserAnswers(settings, named, cruiser).answer([]);
  const baseDir = projectFolder();
  writeFileSync(path.join(baseDir, 'a.ts'), "import './c.mjs';\n");
  writeFileSync(path.join(baseDir, 'c.mjs'), "import './d.mjs';\n");
  writeFileSync(path.join(baseDir, 'd.mjs'), '');

  const inputs = {
    patterns: ['a.ts'],
    settings: { ...settings, options: { outputType: 'json', baseDir } },
  };
  const graph: unknown = JSON.parse(await cruiserCruise(inputs, cruiser));

  expect(listOf(fieldOf(graph, 'modules')).map((item) => fieldOf(item, 'source'))).toEqual([
    'a.ts',
    'c.mjs',
    'd.mjs',
  ]);
});
