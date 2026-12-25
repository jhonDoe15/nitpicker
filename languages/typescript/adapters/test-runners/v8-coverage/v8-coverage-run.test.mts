import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { createRunnerProjects } from '../test-support/runner-project.mts';
import { recordLoadedSources } from './loaded-sources.cjs';
import { startV8Coverage } from './v8-coverage-run.mts';
import { testOptions } from '../test-support/test-options.mts';
import type { Environment } from '../typed/runner-types.mts';

const projects = createRunnerProjects();

afterEach(() => {
  projects.remove();
});

function coverageEnvironment(
  target: string,
  environment: Environment,
): { readonly nodeArguments: readonly string[]; readonly compilerOptions: string | undefined } {
  const projectRoot = projects.project({
    'package.json': { name: 'p' },
    'tsconfig.json': { compilerOptions: { target } },
  });
  const coverage = startV8Coverage(testOptions({ projectRoot }), {
    environment,
    arguments_: [],
    nodeArguments: [],
  });
  coverage.remove();
  return {
    nodeArguments: coverage.nodeArguments,
    compilerOptions: coverage.environment['TS_NODE_COMPILER_OPTIONS'],
  };
}

const FAKE_TYPESCRIPT = [
  "exports.findConfigFile = () => 'tsconfig.json';",
  'exports.sys = {};',
  'exports.getParsedCommandLineOfConfigFile = () => undefined;',
  'exports.convertCompilerOptionsFromJson = () => ({ options: {} });',
  'exports.getEmitScriptTarget = () => 1;',
  'exports.ScriptTarget = { ES2022: 9 };',
].join('\n');

function compilerOptionsWith(
  files: Readonly<Record<string, unknown>>,
  environment: Environment,
): string | undefined {
  const projectRoot = projects.project(
    { 'package.json': { name: 'p' }, ...files },
    { linkDependencies: false },
  );
  const coverage = startV8Coverage(testOptions({ projectRoot }), {
    environment,
    arguments_: [],
    nodeArguments: [],
  });
  coverage.remove();
  return coverage.environment['TS_NODE_COMPILER_OPTIONS'];
}

describe('the ts-node options of a coverage run', () => {
  const fake = { 'node_modules/typescript/index.js': FAKE_TYPESCRIPT };

  it('raises the target when TypeScript cannot parse the config file', () => {
    expect(compilerOptionsWith(fake, {})).toBe(
      '{"target":"es2022","useDefineForClassFields":false}',
    );
  });

  it.each([
    [
      'with a TypeScript that does not load',
      { 'node_modules/typescript/index.js': 'throw 1;' },
      {},
    ],
    ['with options that are not JSON', fake, { TS_NODE_COMPILER_OPTIONS: '{' }],
    ['with options that are no object', fake, { TS_NODE_COMPILER_OPTIONS: '1' }],
  ])('changes nothing in a project %s', (_name, files, environment: Environment) => {
    expect(compilerOptionsWith(files, environment)).toBe(environment['TS_NODE_COMPILER_OPTIONS']);
  });
});

describe('the node options of a coverage run', () => {
  it('preloads the source recorder with --require so require hooks still load the tests', () => {
    expect(coverageEnvironment('es2022', {}).nodeArguments).toEqual([
      '--require',
      path.join(import.meta.dirname, 'loaded-sources.cjs'),
    ]);
  });

  it('raises the ts-node target below ES2022 and keeps the class field semantics', () => {
    expect(coverageEnvironment('es2017', { TS_NODE_COMPILER_OPTIONS: '{"strict":true}' })).toEqual({
      nodeArguments: ['--require', path.join(import.meta.dirname, 'loaded-sources.cjs')],
      compilerOptions: '{"strict":true,"target":"es2022","useDefineForClassFields":false}',
    });
    expect(coverageEnvironment('es2022', {}).compilerOptions).toBeUndefined();
  });
});

describe('the source recorder preloaded into a test process', () => {
  it('asks for the source of project scripts only, not of dependencies or evaluated code', () => {
    const asked: unknown[] = [];
    const urls = ['file:///p/a.js', '/p/b.js', 'file:///p/node_modules/dep/c.js', 'evaluated'];
    const session = {
      on(_event: string, parsed: (message: object) => void): void {
        for (const [scriptId, url] of urls.entries()) {
          parsed({ params: { scriptId, url } });
        }
      },
      post(method: string, params?: object): void {
        asked.push([method, params]);
      },
    };

    Reflect.apply(recordLoadedSources, undefined, [session]);

    expect(asked).toEqual([
      ['Debugger.getScriptSource', { scriptId: 0 }],
      ['Debugger.getScriptSource', { scriptId: 1 }],
      ['Debugger.enable', undefined],
    ]);
  });
});
