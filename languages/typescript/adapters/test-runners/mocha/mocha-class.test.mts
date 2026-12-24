import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryProjectMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { loadMochaClass, runEachFileOnce } from './mocha-class.mts';
import { mochaHooks } from './mocha-files.config.mts';

const writtenProject = temporaryProjectMaker('mocha-class-');

const CLASS_SOURCE = [
  'class Mocha {',
  '  constructor(files) { this.files = files; }',
  '  run() { return this.files; }',
  '}',
  'Mocha.Runner = class Runner {};',
  'module.exports = Mocha;',
].join('\n');

function scriptOf(source: string): string {
  const root = writtenProject({
    'node_modules/mocha/package.json': JSON.stringify({ name: 'mocha', main: './index.js' }),
    'node_modules/mocha/index.js': source,
  });
  return path.join(root, 'bin.js');
}

function fakeMocha(): {
  readonly FakeMocha: new (files: readonly string[]) => { run: (done: string) => string };
  readonly runs: (readonly string[])[];
} {
  const runs: (readonly string[])[] = [];
  class FakeMocha {
    files: readonly string[];

    constructor(files: readonly string[]) {
      this.files = files;
    }

    run(done: string): string {
      runs.push(this.files);
      return done;
    }
  }
  return { FakeMocha, runs };
}

describe('the Mocha module that keeps each test file to one run', () => {
  it('drops the repeats of a file before Mocha runs, in first-seen order', () => {
    const { FakeMocha, runs } = fakeMocha();
    runEachFileOnce(FakeMocha);

    const result = new FakeMocha(['/p/test/b.js', '/p/test/a.js', '/p/test/b.js']).run('done');

    expect([result, runs]).toEqual(['done', [['/p/test/b.js', '/p/test/a.js']]]);
  });
});

describe('the Mocha class of the running script', () => {
  it('is loaded from the packages the script sees', async () => {
    const loaded = await loadMochaClass(scriptOf(CLASS_SOURCE));

    expect([Reflect.get(loaded, 'name'), Reflect.get(loaded.Runner, 'name')]).toStrictEqual([
      'Mocha',
      'Runner',
    ]);
  });

  it.each([
    ['no function', 'module.exports = {};'],
    ['a function without a prototype', 'module.exports = () => {};'],
    ['a class without a Runner', 'module.exports = class Mocha {};'],
  ])('is refused when mocha exports %s', async (_name, source) => {
    await expect(loadMochaClass(scriptOf(source))).rejects.toThrow(
      new TypeError('mocha does not export a class'),
    );
  });

  it('runs each file once after the root hooks load', async () => {
    const script = scriptOf(CLASS_SOURCE);

    await expect(mochaHooks(['node', script])).resolves.toStrictEqual({});
    const loaded = await loadMochaClass(script);
    const run: unknown = Reflect.apply(loaded.prototype.run, { files: ['a', 'a'] }, []);

    expect(run).toStrictEqual(['a']);
  });

  it('adds no hooks when no script is running', async () => {
    await expect(mochaHooks([])).resolves.toStrictEqual({});
  });
});
