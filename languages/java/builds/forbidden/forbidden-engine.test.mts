import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import {
  NO_ENGINE_REASON,
  noJdkReason,
} from '../../../../shared/engine/notices/engine-notices.mts';
import type { EngineStart } from '../../../../shared/engine/engine-run.mts';
import {
  FORBIDDEN_ENGINE_LOG,
  forbiddenApisOnEngine,
  forbiddenApisPlanOf,
} from './forbidden-engine.mts';

const projectWith = useTempProjects('nitpicker-forbidden-engine-');

function setup({ jmods = true }: { jmods?: boolean } = {}) {
  const root = projectWith({});
  const binary = path.join(root, 'nitpicker-engine');
  writeFileSync(binary, '');
  const javaHome = path.join(root, 'jdk');
  mkdirSync(path.join(javaHome, jmods ? 'jmods' : 'bin'), { recursive: true });
  const report = path.join(root, 'report', 'forbidden-apis.txt');
  mkdirSync(path.dirname(report), { recursive: true });
  writeFileSync(report, 'stale');
  return {
    plan: {
      report,
      classDirectories: [path.join(root, 'classes', 'java'), path.join(root, 'classes', 'kotlin')],
      libraries: ['/libs/a.jar', '/libs/b.jar'],
      signatures: path.join(root, 'forbidden-apis.txt'),
      javaHome,
    },
    environment: { NITPICKER_ENGINE: binary },
    log: path.join(root, 'report', FORBIDDEN_ENGINE_LOG),
  };
}

const writing: EngineStart = (argumentList) => {
  writeFileSync(
    String(argumentList[4]),
    'Scanned 1 class file(s) for forbidden API invocations, 0 error(s).\n',
  );
  return { status: 0, stdout: '', stderr: '' };
};

describe('forbiddenApisOnEngine', () => {
  it('runs forbidden-apis with the signatures, report, class path list, --jdk and every class folder', () => {
    const { plan, environment, log } = setup();
    const calls: { argumentList: readonly string[]; jdk: string | undefined; listed: string }[] =
      [];
    const run: EngineStart = (argumentList, options) => {
      const listed = readFileSync(String(argumentList[6]), 'utf8');
      calls.push({ argumentList, jdk: options.environment['NITPICKER_JDK'], listed });
      return writing(argumentList, options);
    };

    expect(forbiddenApisOnEngine(plan, environment, { run })).toBe(true);
    const listFile = String(calls[0]?.argumentList[6]);
    expect(calls).toEqual([
      {
        argumentList: [
          'forbidden-apis',
          ...['--signatures', plan.signatures],
          ...['--out', plan.report],
          ...['--classpath', listFile],
          ...['--jdk', plan.javaHome],
          ...plan.classDirectories,
        ],
        jdk: undefined,
        listed: '/libs/a.jar\n/libs/b.jar\n',
      },
    ]);
    expect(existsSync(listFile)).toBe(false);
    expect(readFileSync(log, 'utf8')).toBe('the engine wrote this report\n');
    expect(readFileSync(plan.report, 'utf8')).toContain('Scanned 1 class file(s)');
  });

  it('leaves the check to forbiddenapis, with no report, when the engine is off', () => {
    const { plan, log } = setup();
    let called = false;
    const run: EngineStart = () => {
      called = true;
      return { status: 0, stdout: '', stderr: '' };
    };

    expect(forbiddenApisOnEngine(plan, { NITPICKER_ENGINE: 'off' }, { run })).toBe(false);
    expect(called).toBe(false);
    expect(existsSync(plan.report)).toBe(false);
    expect(readFileSync(log, 'utf8')).toBe(`forbiddenapis runs: ${NO_ENGINE_REASON}\n`);
  });

  it('leaves the check to forbiddenapis when the JDK has no class files the engine reads', () => {
    const { plan, environment } = setup({ jmods: false });
    const written: string[] = [];

    const covered = forbiddenApisOnEngine(plan, environment, {
      run: writing,
      log: { write: (text) => written.push(text) },
    });

    expect(covered).toBe(false);
    expect(existsSync(plan.report)).toBe(false);
    expect(written).toEqual([
      `nitpicker: the engine did not check forbidden APIs, forbiddenapis does: ${noJdkReason(plan.javaHome)}\n`,
    ]);
  });

  it('leaves the check to forbiddenapis and drops a partial report when the engine hands it back', () => {
    const { plan, environment, log } = setup();
    const handedBack: EngineStart = (argumentList) => {
      writeFileSync(String(argumentList[4]), 'partial');
      return { status: 3, stdout: '', stderr: 'forbidden-apis: no class files in the folders\n' };
    };

    expect(forbiddenApisOnEngine(plan, environment, { run: handedBack })).toBe(false);
    expect(existsSync(plan.report)).toBe(false);
    expect(readFileSync(log, 'utf8')).toBe(
      'forbiddenapis runs: forbidden-apis: no class files in the folders\n',
    );
  });

  it('gives the exit status when the engine fails without a message', () => {
    const { plan, environment, log } = setup();
    const silent: EngineStart = () => ({ status: 4, stdout: '', stderr: '' });

    expect(forbiddenApisOnEngine(plan, environment, { run: silent })).toBe(false);
    expect(readFileSync(log, 'utf8')).toBe('forbiddenapis runs: exit status 4\n');
  });

  it('reads a plan file', () => {
    const { plan } = setup();

    expect(forbiddenApisPlanOf(plan)).toEqual(plan);
  });
});
