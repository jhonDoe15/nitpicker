import {
  chmodSync,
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
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { springArchTask } from './maven-spring-arch.mts';
import { runSteps } from '../../../../shared/engine/module/engine-steps.mts';

const roots: string[] = [];
let savedCache: string | undefined;

function temporary() {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-spring-arch-unit-'));
  roots.push(root);
  return root;
}

function moduleIn(root: string) {
  const basedir = path.join(root, 'module');
  const outputDirectory = path.join(basedir, 'target', 'classes');
  const reportDir = path.join(basedir, 'target', 'nitpicker');
  mkdirSync(outputDirectory, { recursive: true });
  mkdirSync(reportDir, { recursive: true });
  const testOutputDirectory = path.join(basedir, 'target', 'test-classes');
  return { module: { basedir, outputDirectory, testOutputDirectory }, reportDir };
}

function jdkWithModules() {
  const jdk = temporary();
  mkdirSync(path.join(jdk, 'bin'));
  writeFileSync(path.join(jdk, 'bin', 'java'), '');
  mkdirSync(path.join(jdk, 'jmods'));
  return jdk;
}

beforeEach(() => {
  savedCache = process.env['XDG_CACHE_HOME'];
  process.env['XDG_CACHE_HOME'] = temporary();
});

afterEach(() => {
  if (savedCache === undefined) {
    delete process.env['XDG_CACHE_HOME'];
  } else {
    process.env['XDG_CACHE_HOME'] = savedCache;
  }
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('springArchTask', () => {
  it('does nothing for a module that runs no architecture rules', () => {
    const { module, reportDir } = moduleIn(temporary());

    runSteps(
      springArchTask({
        module,
        reportDir,
        springArch: false,
        classpaths: { mainCompile: [], testCompile: [] },
        springRoles: undefined,
        environment: { NITPICKER_ENGINE: 'off' },
      }),
    );

    expect(readdirSync(reportDir)).toEqual([]);
  });

  it('writes an empty report and a notice, and compiles nothing, when the engine is off', () => {
    const { module, reportDir } = moduleIn(temporary());
    writeFileSync(path.join(reportDir, 'spring-arch.json'), 'stale');

    runSteps(
      springArchTask({
        module,
        reportDir,
        springArch: true,
        classpaths: { mainCompile: [], testCompile: [] },
        springRoles: undefined,
        environment: { JAVA_HOME: jdkWithModules(), NITPICKER_ENGINE: 'off' },
      }),
    );

    expect(readFileSync(path.join(reportDir, 'spring-arch.json'), 'utf8')).toBe(
      '{"root":"","violations":[]}\n',
    );
    expect(existsSync(path.join(reportDir, 'engine-notice-spring-arch.json'))).toBe(true);
    expect(readdirSync(String(process.env['XDG_CACHE_HOME']))).toEqual([]);
  });

  it('lets the engine write the report and compiles nothing when it ran', () => {
    const scope = moduleIn(temporary());
    const engine = path.join(temporary(), 'nitpicker-engine');
    writeFileSync(
      engine,
      `#!${process.execPath}\nrequire('node:fs').writeFileSync(process.argv[3], 'engine');\n`,
    );
    chmodSync(engine, 0o755);

    runSteps(
      springArchTask({
        module: scope.module,
        reportDir: scope.reportDir,
        springArch: true,
        classpaths: { mainCompile: [], testCompile: [] },
        springRoles: 'roles.txt',
        timeoutMs: 20_000,
        environment: { JAVA_HOME: jdkWithModules(), NITPICKER_ENGINE: engine },
      }),
    );

    expect(readFileSync(path.join(scope.reportDir, 'spring-arch.json'), 'utf8')).toBe('engine');
    expect(readdirSync(String(process.env['XDG_CACHE_HOME']))).toEqual([]);
  });
});
