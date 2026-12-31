import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { classNamesIn, splitJdepsEdges, writeJdepsReports } from './jdeps-reports.mts';

const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

const JDEPS = [
  'classes -> java.base',
  'test-classes -> classes',
  '   shop.Cart                 -> java.lang.Object        java.base',
  '   shop.Cart$Line            -> shop.Cart               classes',
  '   shop.CartTest             -> shop.Cart               classes',
  '   shop.CartTest             -> org.junit.jupiter.api.Test not found',
  '',
].join('\n');

describe('splitJdepsEdges', () => {
  it('splits the output of one jdeps run by the side that declares the source class', () => {
    expect(
      splitJdepsEdges(JDEPS, {
        mainClasses: new Set(['shop.Cart', 'shop.Cart$Line']),
        testClasses: new Set(['shop.CartTest']),
      }),
    ).toEqual({
      main: [JDEPS.split('\n')[2], JDEPS.split('\n')[3], ''].join('\n'),
      test: [JDEPS.split('\n')[4], JDEPS.split('\n')[5], ''].join('\n'),
    });
  });

  it('keeps a class both sides declare on the main side', () => {
    const { main, test } = splitJdepsEdges(JDEPS, {
      mainClasses: new Set(['shop.CartTest']),
      testClasses: new Set(['shop.CartTest']),
    });

    expect(main.split('\n').filter(Boolean)).toHaveLength(2);
    expect(test).toBe('');
  });
});

describe('classNamesIn', () => {
  it('lists binary names without module-info and package-info, and nothing for a missing directory', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-jdeps-'));
    roots.push(root);
    for (const name of ['shop/Cart.class', 'shop/Cart$Line.class', 'shop/package-info.class']) {
      mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
      writeFileSync(path.join(root, name), '');
    }
    writeFileSync(path.join(root, 'module-info.class'), '');

    expect(classNamesIn(root)).toEqual(['shop.Cart', 'shop.Cart$Line']);
    expect(classNamesIn(path.join(root, 'missing'))).toEqual([]);
  });
});

describe('writeJdepsReports', () => {
  it('splits output of any size, read in chunks, and keeps no copy of it', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-jdeps-'));
    roots.push(root);
    const classes = { main: 'main/shop/Größe.class', test: 'test/shop/GrößeTest.class' };
    for (const name of Object.values(classes)) {
      mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
      writeFileSync(path.join(root, name), '');
    }
    const mainLine = '   shop.Größe -> java.lang.Object java.base';
    const testLine = '   shop.GrößeTest -> shop.Größe classes';
    const count = 40_000;
    const output = path.join(root, 'output.txt');
    writeFileSync(output, `classes -> java.base\n${`${mainLine}\n${testLine}\n`.repeat(count)}`);
    const command = path.join(root, 'jdeps');
    writeFileSync(command, `#!/bin/sh\ncat '${output}'\n`);
    chmodSync(command, 0o755);
    const reportDir = path.join(root, 'reports');
    mkdirSync(reportDir);

    writeJdepsReports({
      command,
      cwd: root,
      mainDirectories: [path.join(root, 'main')],
      testDirectories: [path.join(root, 'test')],
      reportDir,
      environment: { NITPICKER_ENGINE: 'off' },
    });

    const report = (name: string): string => readFileSync(path.join(reportDir, name), 'utf8');
    expect(report('jdeps.txt')).toBe(`${mainLine}\n`.repeat(count));
    expect(report('jdeps-test.txt')).toBe(`${testLine}\n`.repeat(count));
    expect(report('jdeps-classes.txt')).toBe('shop.Größe\n');
    expect(readdirSync(reportDir).toSorted()).toEqual([
      'jdeps-classes.txt',
      'jdeps-test.txt',
      'jdeps.txt',
    ]);
  });
  it('splits the edges the engine wrote and never starts jdeps', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-jdeps-'));
    roots.push(root);
    for (const name of ['main/shop/Cart.class', 'test/shop/CartTest.class']) {
      mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
      writeFileSync(path.join(root, name), '');
    }
    const engine = path.join(root, 'engine');
    writeFileSync(
      engine,
      '#!/bin/sh\nprintf "   shop.Cart -> java.lang.Object   classes\\n   shop.CartTest -> shop.Cart   classes\\n" > "$3"\n',
    );
    chmodSync(engine, 0o755);
    const reportDir = path.join(root, 'reports');
    mkdirSync(reportDir);

    writeJdepsReports({
      command: path.join(root, 'no-jdeps'),
      cwd: root,
      mainDirectories: [path.join(root, 'main')],
      testDirectories: [path.join(root, 'test')],
      reportDir,
      environment: { NITPICKER_ENGINE: engine },
    });

    const report = (name: string): string => readFileSync(path.join(reportDir, name), 'utf8');
    expect(report('jdeps.txt')).toBe('   shop.Cart -> java.lang.Object   classes\n');
    expect(report('jdeps-test.txt')).toBe('   shop.CartTest -> shop.Cart   classes\n');
    expect(readdirSync(reportDir).toSorted()).toEqual([
      'jdeps-classes.txt',
      'jdeps-test.txt',
      'jdeps.txt',
    ]);
  });
});

describe('writeJdepsReports with a jdeps that fails', () => {
  const run = (
    answer: (args: readonly string[]) => {
      readonly status?: number;
      readonly stderr?: string;
      readonly error?: Error;
    },
    files: readonly string[] = ['main/shop/Cart.class'],
  ) => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-jdeps-'));
    roots.push(root);
    for (const name of [...files, 'reports/.keep']) {
      mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
      writeFileSync(path.join(root, name), '');
    }
    writeJdepsReports({
      command: 'jdeps',
      cwd: root,
      mainDirectories: [path.join(root, 'main')],
      testDirectories: [path.join(root, 'test')],
      reportDir: path.join(root, 'reports'),
      spawn: (_command, args) => ({
        pid: 0,
        output: [],
        stdout: '',
        stderr: '',
        signal: null,
        status: null,
        ...answer(args),
      }),
      environment: { NITPICKER_ENGINE: 'off' },
    });
    return path.join(root, 'reports');
  };

  it.each([
    ['exits with a failure', { status: 2, stderr: 'bad class' }, 'exit code 2: bad class'],
    ['cannot start', { error: new Error('spawn jdeps ENOENT') }, 'spawn jdeps ENOENT'],
  ])('fails when jdeps %s', (_name, result, message) => {
    expect(() => run(() => result)).toThrow(message);
  });

  it('hands jdeps copies of the class folders without their module descriptor', () => {
    const listed: string[][] = [];
    const answer = (args: readonly string[]) => {
      listed.push(args.slice(2).flatMap((folder) => readdirSync(folder)));
      return { status: 0 };
    };

    run(answer, ['main/module-info.class', 'main/Cart.class', 'test/CartTest.class']);

    expect(listed).toEqual([['Cart.class', 'CartTest.class']]);
  });

  it('starts no jdeps and writes empty reports when no class was compiled', () => {
    const reports = run(() => {
      throw new Error('jdeps must not start');
    }, []);

    expect(readFileSync(path.join(reports, 'jdeps.txt'), 'utf8')).toBe('');
  });
});
