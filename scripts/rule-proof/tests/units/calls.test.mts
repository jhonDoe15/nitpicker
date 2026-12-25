import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryProjectMaker } from '../../../../core/test-support/temporary-roots.mts';
import { callFor, type Target } from '../../calls.mts';
import { engineIn, sampleProof, type Shape } from './samples.mts';

const JAVAC = `#!/usr/bin/env node
require('node:fs').writeFileSync('javac.json', JSON.stringify(process.argv.slice(2)));
`;
function listing(rules: readonly Shape[]): string {
  return `#!/usr/bin/env node\nprocess.stdout.write('${JSON.stringify(rules)}');\n`;
}

const project = temporaryProjectMaker('rule-proof-calls-');

function target(
  folder: string,
  proof: Shape,
  jars: readonly string[] = [],
  rules: Shape[] = [],
): Target {
  const tools = { engine: listing(rules), javac: JAVAC, valgrind: '', environment: process.env };
  const found = { dir: folder, files: ['A.java'], every: ['A.java'], jars, runtimeJars: [] };
  return { engine: engineIn(folder, tools), proof: sampleProof(proof), found, processors: true };
}

describe('the call for a proof', () => {
  it('runs the own command of a command proof on the engine', () => {
    const folder = project({});
    const command = { runner: 'command', command: ['probe', '{dir}', '{out}'], engineArgs: ['-q'] };
    const out = path.join(folder, 'report.json');

    expect(callFor(target(folder, command), folder, 'proven')).toEqual({
      args: ['probe', folder, out, '-q'],
      out,
    });
  });

  it('compares a command proof through the language command of the engine', () => {
    const folder = project({});
    const command = { runner: 'command', command: ['probe'] };
    const run = target(folder, command, [], [{ id: 'todo', group: 'engine' }]);
    const list = path.join(folder, 'files.txt');
    const out = path.join(folder, 'report.json');

    expect(callFor(run, folder, 'others')).toEqual({
      args: ['java', '--files', list, '--rules', 'todo', '--out', out, '--xpath-rules', 'all.json'],
      out,
    });
  });

  it('lists a TypeScript file with its place on disk and its name in the case', () => {
    const folder = project({});
    const run = target(folder, { language: 'typescript' });

    const { args } = callFor(run, folder, 'proven');

    const list = path.join(folder, 'files.txt');
    const out = path.join(folder, 'report.json');
    expect(args).toEqual(['typescript-lint', '--files', list, '--rules', 'bug', '--out', out]);
    expect(readFileSync(list, 'utf8')).toBe(`${path.join(folder, 'A.java')}\tA.java\n`);
  });

  it('compiles an effects case with its class path and annotation processors', () => {
    const folder = project({});
    const run = target(folder, { runner: 'effects', engineArgs: ['-q'] }, ['a.jar', 'b.jar']);
    const classes = path.join(folder, 'classes');

    expect(callFor(run, folder, 'proven')).toEqual({
      args: ['-q', 'effects', path.join(folder, 'request.json')],
      out: path.join(folder, 'effects.json'),
    });
    expect(JSON.parse(readFileSync(path.join(folder, 'javac.json'), 'utf8'))).toEqual([
      '-d',
      classes,
      '-proc:full',
      '-nowarn',
      '-g',
      '-classpath',
      ['a.jar', 'b.jar'].join(path.delimiter),
      'A.java',
    ]);
  });

  it('gives an effects case the folders of its settings files, each once', () => {
    const folder = project({});
    const run = target(folder, { runner: 'effects' });
    const settings = ['conf/a.yml', 'conf/b.yml', 'res/application.yml'];
    const found = { ...run.found, every: ['A.java', ...settings] };

    callFor({ ...run, found }, folder, 'proven');

    const request = readFileSync(path.join(folder, 'request.json'), 'utf8');
    expect(JSON.parse(request)).toEqual({
      modules: [
        {
          id: 'case',
          main: [path.join(folder, 'classes')],
          classpath: [],
          resources: [path.join(folder, 'conf'), path.join(folder, 'res')],
          output: path.join(folder, 'effects.json'),
        },
      ],
    });
  });

  it('refuses to compare with an engine that lists no other rule', () => {
    const folder = project({});

    expect(() => callFor(target(folder, {}), folder, 'others')).toThrow(
      'the engine lists no java rule to compare with',
    );
  });
});
