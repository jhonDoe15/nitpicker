import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { main } from './gradle-guards.mts';

const roots: string[] = [];
const JAVA_HOME = process.env['JAVA_HOME'];
const JAVAC = JAVA_HOME ? path.join(JAVA_HOME, 'bin', 'javac') : 'javac';

beforeEach(() => {
  vi.stubEnv('JAVA_TOOL_OPTIONS', undefined);
});

afterEach(() => {
  vi.unstubAllEnvs();
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function moduleWithPlan(
  root: string,
  key: string,
  plan: unknown,
): { key: string; reportRoot: string } {
  const reportRoot = path.join(root, 'reports', key);
  mkdirSync(reportRoot, { recursive: true });
  if (plan !== undefined) {
    writeFileSync(path.join(reportRoot, 'guards-plan.json'), JSON.stringify(plan));
  }
  return { key, reportRoot };
}

const ENGINE = { environment: process.env, log: () => undefined };

describe('gradle-guards', () => {
  it('writes the permits and lint reports of a module that wrote a guards plan, and nothing without one', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-gradle-guards-'));
    roots.push(root);
    const basedir = path.join(root, 'app');
    const source = path.join(basedir, 'src/main/java/demo/A.java');
    mkdirSync(path.dirname(source), { recursive: true });
    writeFileSync(source, 'package demo;\nclass A {\n  java.util.List names;\n}\n');
    const lint = {
      root,
      basedir,
      reportRoot: root,
      sources: [source],
      generatedSources: [],
      classDirectory: path.join(basedir, 'build/classes/java/main'),
      classpath: [],
      processorPath: [],
      javac: JAVAC,
      compiler: { release: null, source: '17', target: '17', encoding: null, args: [] },
      workDirectory: path.join(basedir, 'build/nitpicker-lint/work'),
      cacheDirectory: path.join(basedir, 'build/nitpicker-lint'),
    };
    const planned = moduleWithPlan(root, 'module-app', { classDirectories: [], lint });
    const unplanned = moduleWithPlan(root, 'module-legacy', undefined);

    main([planned.reportRoot], ENGINE);
    main([unplanned.reportRoot], ENGINE);

    expect(readFileSync(path.join(planned.reportRoot, 'permits.txt'), 'utf8')).toBe('');
    expect(
      readFileSync(path.join(planned.reportRoot, 'javac-lint.txt'), 'utf8')
        .split('\n')
        .filter((line) => line.includes('warning: [rawtypes]')),
    ).toEqual(['app/src/main/java/demo/A.java:3: warning: [rawtypes] found raw type: List']);
    expect(existsSync(path.join(basedir, 'build/nitpicker-lint/javac-lint.txt'))).toBe(true);
    expect(existsSync(path.join(unplanned.reportRoot, 'permits.txt'))).toBe(false);
  });

  it('runs the guards of the report folder it is started with as a script', async () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-gradle-guards-'));
    roots.push(root);
    const { reportRoot } = moduleWithPlan(root, 'module-legacy', undefined);
    const originalArguments = process.argv;
    process.argv = [
      process.execPath,
      path.join(import.meta.dirname, 'gradle-guards.mts'),
      reportRoot,
    ];
    vi.resetModules();

    try {
      await import('./gradle-guards.mts');
    } finally {
      process.argv = originalArguments;
    }

    expect(readdirSync(reportRoot)).toEqual([]);
  });

  it('asks for the report folder', () => {
    expect(() => {
      main([], ENGINE);
    }).toThrow('gradle-guards needs <report dir> [<base project root>]');
  });

  it.each([['3'], ['null']])('rejects a guards plan that holds %s', (plan) => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-gradle-guards-'));
    roots.push(root);
    const { reportRoot } = moduleWithPlan(root, 'module-app', undefined);
    writeFileSync(path.join(reportRoot, 'guards-plan.json'), plan);

    expect(() => {
      main([reportRoot], ENGINE);
    }).toThrow('guards-plan.json must hold an object');
  });
});
