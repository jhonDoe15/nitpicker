import { chmodSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../shared/engine/engine-binary.mts';
import { engineEnvironment } from '../../../shared/engine/engine-environment.config.mts';
import { temporaryRepositories } from '../../test-support/temporary-repositories.mts';
import { main, recordEngine, recordOwnCheck, recordingCalls } from './engine-recording.mts';

const repository = temporaryRepositories('nitpicker-engine-recording-');
const realEngine = findEngine(engineEnvironment());

const EXECUTABLE = 0o755;
const ENGINE = `#!${process.execPath}
const { appendFileSync } = require('node:fs');
appendFileSync('calls.txt', process.argv[2] + ' ' + process.env.LLVM_PROFILE_FILE + '\\n');
`;

function ownCheck(toolErrors: string, status = 0): string {
  return `import { appendFileSync, mkdirSync, writeFileSync } from 'node:fs';
const { NITPICKER_ENGINE: engine, LLVM_PROFILE_FILE: place } = process.env;
appendFileSync('check.json', JSON.stringify({ args: process.argv.slice(2), engine, place }));
const report = process.argv.at(-1) ?? '';
mkdirSync(report, { recursive: true });
writeFileSync(report + '/tool-errors.json', ${JSON.stringify(toolErrors)});
process.exitCode = ${String(status)};
`;
}

const sources = {
  'engine/tests/fixtures/a/A.java': 'class A {}\n',
  'engine/tests/fixtures/web/in-a-fixture.ts': 'export {};\n',
  'engine/tests/rules/all.json': '[]\n',
  'engine/src/main.rs': 'fn main() {}\n',
  'core/cli.mts': ownCheck('[]\n'),
};

function listing(files: readonly string[] = Object.keys(sources)) {
  return (...patterns: readonly string[]): string[] =>
    files.filter((file) =>
      patterns.some((pattern) => {
        const [folder = '', ending = ''] = pattern.split('*');
        return file.startsWith(folder) && file.endsWith(ending);
      }),
    );
}

function engineWith(body = ENGINE): string {
  const file = path.join(repository({ 'engine.cjs': body }), 'engine.cjs');
  chmodSync(file, EXECUTABLE);
  return file;
}

function recordingWith(engine: string) {
  const root = repository(sources);
  const recordings = path.join(root, 'recordings');
  return { engine, root, recordings, tracked: listing(), environment: engineEnvironment() };
}

function lines(file: string): string[] {
  return readFileSync(file, 'utf8').trim().split('\n');
}

describe('recordingCalls', () => {
  it('covers the commands and rule families that most of a run is spent in', () => {
    const lists = repository({});

    const calls = recordingCalls(listing(), lists);

    const java = 'java --files java-from-root.txt';
    expect(calls.map((call) => call.join(' ').replaceAll(`${lists}${path.sep}`, ''))).toEqual([
      java,
      `${java} --rules _ErrorProne`,
      `${java} --rules _XPath --xpath-rules engine/tests/rules/all.json`,
      `${java} --rules _SpotBugs`,
      `${java} --rules _JavacLint`,
      `${java} --rules Checkstyle`,
      'java-reuse --files java-from-root.txt',
      'context --language java --project engine/tests/fixtures --files java-from-folder.txt',
      'call-sites --language java --project engine/tests/fixtures --files java-from-folder.txt',
      'typescript-lint --files typescript-from-root.txt',
      'typescript-reuse --files typescript-from-root.txt',
      'typescript-structure --files typescript-from-root.txt',
      'context --language typescript --project . --files typescript-from-folder.txt',
      'call-sites --language typescript --project . --files typescript-from-folder.txt',
      'rust --files rust-from-root.txt --depth --imports',
      'rust-structure engine/src',
      'rust-reuse engine/src',
      'context --language rust --project engine/src --files rust-from-folder.txt',
      'call-sites --language rust --project engine/src --files rust-from-folder.txt',
    ]);
  });

  it('lists the files of each language, fixtures only for Java', () => {
    const lists = repository({});

    recordingCalls(listing(), lists);

    const written = readdirSync(lists).map((name) => [name, lines(path.join(lists, name))]);
    expect(Object.fromEntries(written)).toEqual({
      'java-from-folder.txt': ['a/A.java'],
      'java-from-root.txt': ['engine/tests/fixtures/a/A.java'],
      'rust-from-folder.txt': ['main.rs'],
      'rust-from-root.txt': ['engine/src/main.rs'],
      'typescript-from-folder.txt': ['core/cli.mts'],
      'typescript-from-root.txt': ['core/cli.mts'],
    });
  });

  it('also records the Java commands on every fourth file of real Java code', () => {
    const lists = repository({});
    const files = ['a/A.java', 'a/B.java', 'a/C.java', 'a/D.java', 'b/E.java'];

    const calls = recordingCalls(listing(), lists, { folder: 'real', files });

    const own = recordingCalls(listing(), repository({}));
    const real = calls.filter((call) => call.some((part) => part.includes('real')));
    expect(real.map(([command]) => command)).toEqual([
      ...Array.from({ length: 6 }, () => 'java'),
      'java-reuse',
      'context',
      'call-sites',
    ]);
    expect(calls).toHaveLength(own.length + real.length);
    expect(lines(path.join(lists, 'real-java-from-root.txt'))).toEqual([
      'real/a/A.java',
      'real/b/E.java',
    ]);
    expect(lines(path.join(lists, 'real-java-from-folder.txt'))).toEqual(['a/A.java', 'b/E.java']);
  });

  it('fails when a language has no file to record on', () => {
    const tracked = listing(['engine/tests/fixtures/a/A.java', 'core/cli.mts']);

    expect(() => recordingCalls(tracked, repository({}))).toThrow(
      'no rust files to record the engine on',
    );
  });
});

describe('recordEngine', () => {
  it('runs every call with one place for the recordings', () => {
    const recording = recordingWith(engineWith());

    const count = recordEngine(recording);

    const calls = lines(path.join(recording.root, 'calls.txt'));
    expect(calls).toHaveLength(count);
    const place = path.join(recording.recordings, '%m.profraw');
    expect(new Set(calls.map((call) => call.replace(/^\S+ /u, '')))).toEqual(new Set([place]));
  });

  it.skipIf(realEngine === undefined)('makes only calls that the engine answers', () => {
    const recording = recordingWith(realEngine ?? '');

    const count = recordEngine(recording);

    const answers = path.join(recording.recordings, 'answers');
    const written = readdirSync(answers).filter((name) => !name.endsWith('.txt'));
    expect(written).toHaveLength(count);
    expect(written.filter((name) => statSync(path.join(answers, name)).size === 0)).toEqual([]);
  });

  it('stops at a call that fails', () => {
    const recording = recordingWith(engineWith(`#!${process.execPath}\nprocess.exitCode = 3;\n`));

    expect(() => recordEngine(recording)).toThrow(/ exited with 3$/u);
  });

  it('stops when the engine cannot start', () => {
    expect(() => recordEngine(recordingWith('/missing/engine'))).toThrow(
      'spawnSync /missing/engine ENOENT',
    );
  });
});

describe('recordOwnCheck', () => {
  function check(cli: string) {
    const recording = { ...recordingWith('/engine'), root: repository({ 'core/cli.mts': cli }) };
    return {
      recording,
      run: () => {
        recordOwnCheck(recording);
      },
    };
  }

  it.each([0, 1])('runs the whole check on the engine and accepts exit %i', (status) => {
    const { recording, run } = check(ownCheck('[]\n', status));

    run();

    expect(JSON.parse(readFileSync(path.join(recording.root, 'check.json'), 'utf8'))).toEqual({
      args: [
        ...['--all', '--quick', '--no-cache'],
        ...['--output', path.join(recording.recordings, 'own-check')],
      ],
      engine: '/engine',
      place: path.join(recording.recordings, '%m.profraw'),
    });
  });

  it.each([
    [
      'a tool error next to findings',
      ownCheck('[{"message":"boom"}]\n', 1),
      '1: [{"message":"boom"}]',
    ],
    ['a tool error', ownCheck('[{"message":"boom"}]\n', 2), '2: [{"message":"boom"}]'],
    ['another exit status', ownCheck('[]\n', 3), '3: []'],
    ['no report', 'process.exitCode = 1;\n', '1: no report'],
  ])('stops at %s', (_problem, cli, said) => {
    expect(check(cli).run).toThrow(`the own check exited with ${said}`);
  });

  it('does not take an older report for its own', () => {
    const { recording, run } = check(ownCheck('[]\n'));
    run();
    writeFileSync(path.join(recording.root, 'core/cli.mts'), 'process.exitCode = 1;\n');

    expect(run).toThrow('the own check exited with 1: no report');
  });
});

describe('main', () => {
  function run(...args: readonly string[]) {
    const root = repository(sources);
    const [out, err]: [string[], string[]] = [[], []];
    const code = main(args, {
      root,
      tracked: listing(),
      javaFiles: () => ['A.java'],
      environment: engineEnvironment(),
      out: { write: (text) => out.push(text) },
      err: { write: (text) => err.push(text) },
    });
    return { code, out, err, made: readdirSync(root).includes('recordings') };
  }

  it('records into the folder it is given', () => {
    expect(run(engineWith(), 'recordings')).toEqual({
      code: 0,
      out: ['Recorded 20 calls of the engine and the check of this repository\n'],
      err: [],
      made: true,
    });
  });

  it('records on the folder of real Java code it is given', () => {
    expect(run(engineWith(), 'recordings', 'real').out).toEqual([
      'Recorded 29 calls of the engine and the check of this repository\n',
    ]);
  });

  it.each([[[]], [['engine']]])('asks for what is missing after %j', (args) => {
    expect(run(...args)).toEqual({
      code: 2,
      out: [],
      err: [
        'usage: cli.mts <engine built with -Cprofile-generate> <folder for the recordings>' +
          ' [<folder of real Java code>]\n',
      ],
      made: false,
    });
  });
});
