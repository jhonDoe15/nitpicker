import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { listOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';
import {
  NO_ENGINE_REASON,
  noJdkReason,
} from '../../../../shared/engine/notices/engine-notices.mts';
import type { EngineStart } from '../../../../shared/engine/engine-run.mts';
import {
  SPRING_ARCH_ENGINE_LOG,
  springArchEnginePlanOf,
  springArchOnEngine,
} from './spring-arch-engine.mts';

const projectWith = useTempProjects('nitpicker-spring-arch-engine-');

const SPRING_ARCH_NOTICE = {
  step: 'spring-arch',
  tool: 'archunit',
  label: 'ArchUnit',
  unchecked: 'The Spring architecture rules',
};

function setup({ jmods = true }: { jmods?: boolean } = {}) {
  const root = projectWith({});
  const binary = path.join(root, 'nitpicker-engine');
  writeFileSync(binary, '');
  const javaHome = path.join(root, 'jdk');
  mkdirSync(path.join(javaHome, jmods ? 'jmods' : 'bin'), { recursive: true });
  const output = path.join(root, 'report', 'spring-arch.json');
  mkdirSync(path.dirname(output), { recursive: true });
  writeFileSync(output, 'stale');
  return {
    plan: {
      output,
      main: [path.join(root, 'classes', 'main'), path.join(root, 'classes', 'kotlin')],
      unitTests: [path.join(root, 'classes', 'test')],
      otherTests: [],
      classpath: ['/libs/spring-context.jar', '/libs/spring-web.jar'],
      roles: path.join(root, 'roles.txt'),
      javaHome,
    },
    environment: { NITPICKER_ENGINE: binary },
    log: path.join(root, 'report', SPRING_ARCH_ENGINE_LOG),
  };
}

const EMPTY = '{"root":"","violations":[]}\n';

function noticeIn({ output }: { readonly output: string }): unknown {
  const file = path.join(path.dirname(output), 'engine-notice-spring-arch.json');
  return existsSync(file) ? parseJson(readFileSync(file, 'utf8')) : undefined;
}

const writing: EngineStart = (argumentList) => {
  writeFileSync(String(argumentList[1]), '{"root":null,"violations":[]}\n');
  return { status: 0, stdout: '', stderr: '' };
};

describe('springArchOnEngine', () => {
  it('runs the spring-arch subcommand with the directories, class path, roles and --jdk, not NITPICKER_JDK', () => {
    const { plan, environment, log } = setup();
    const calls: { argumentList: readonly string[]; jdk: string | undefined; listed: string }[] =
      [];
    const run: EngineStart = (argumentList, options) => {
      const listed = readFileSync(String(argumentList[6]), 'utf8');
      calls.push({ argumentList, jdk: options.environment['NITPICKER_JDK'], listed });
      return writing(argumentList, options);
    };

    expect(springArchOnEngine(plan, environment, { run })).toBe(true);
    const classpathFile = String(calls[0]?.argumentList[6]);
    expect(calls).toEqual([
      {
        argumentList: [
          'spring-arch',
          plan.output,
          plan.main.join(path.delimiter),
          plan.unitTests.join(path.delimiter),
          '',
          '--classpath',
          classpathFile,
          '--roles',
          plan.roles,
          '--jdk',
          plan.javaHome,
        ],
        jdk: undefined,
        listed: '/libs/spring-context.jar\n/libs/spring-web.jar\n',
      },
    ]);
    expect(existsSync(classpathFile)).toBe(false);
    expect(readFileSync(log, 'utf8')).toBe('the engine ran the Spring architecture rules\n');
  });

  it('writes an empty report and a notice, and starts nothing, when the engine is off', () => {
    const { plan, log } = setup();
    let called = false;
    const run: EngineStart = () => {
      called = true;
      return { status: 0, stdout: '', stderr: '' };
    };

    expect(springArchOnEngine(plan, { NITPICKER_ENGINE: 'off' }, { run })).toBe(true);
    expect(called).toBe(false);
    expect(readFileSync(plan.output, 'utf8')).toBe(EMPTY);
    expect(readFileSync(log, 'utf8')).toBe(`not checked: ${NO_ENGINE_REASON}\n`);
    expect(noticeIn(plan)).toEqual({
      ...SPRING_ARCH_NOTICE,
      reason: NO_ENGINE_REASON,
      failed: false,
    });
  });

  it('writes a notice, not an ArchUnit run, when the JDK has no class files the engine reads', () => {
    const { plan, environment } = setup({ jmods: false });
    const written: string[] = [];

    expect(
      springArchOnEngine(plan, environment, {
        run: writing,
        log: { write: (text) => written.push(text) },
      }),
    ).toBe(true);
    expect(readFileSync(plan.output, 'utf8')).toBe(EMPTY);
    expect(noticeIn(plan)).toEqual({
      ...SPRING_ARCH_NOTICE,
      reason: noJdkReason(plan.javaHome),
      failed: false,
    });
    expect(written).toHaveLength(1);
  });

  it('writes a failure notice with the reason when the engine fails', () => {
    const { plan, environment } = setup();
    const failing: EngineStart = (argumentList) => {
      writeFileSync(String(argumentList[1]), 'partial');
      return { status: 1, stdout: '', stderr: 'cannot write the report\n' };
    };

    expect(springArchOnEngine(plan, environment, { run: failing })).toBe(true);
    expect(readFileSync(plan.output, 'utf8')).toBe(EMPTY);
    expect(noticeIn(plan)).toEqual({
      ...SPRING_ARCH_NOTICE,
      reason: 'the engine failed: cannot write the report',
      failed: true,
    });
    expect(springArchOnEngine(plan, environment, { run: writing })).toBe(true);
    expect(noticeIn(plan)).toBeUndefined();
  });

  it('starts the engine binary itself and omits the roles when the plan has none', () => {
    const { plan, environment, log } = setup();
    const script = [
      `#!${process.execPath}`,
      "const { writeFileSync } = require('node:fs');",
      'writeFileSync(process.argv[3], JSON.stringify(process.argv.slice(4)));',
    ].join('\n');
    writeFileSync(environment.NITPICKER_ENGINE, script);
    chmodSync(environment.NITPICKER_ENGINE, 0o755);

    expect(springArchOnEngine({ ...plan, roles: undefined }, environment)).toBe(true);
    const args = textsOf(listOf(parseJson(readFileSync(plan.output, 'utf8'))));
    expect(args.slice(0, 4)).toEqual([
      plan.main.join(path.delimiter),
      plan.unitTests.join(path.delimiter),
      '',
      '--classpath',
    ]);
    expect(args.slice(5)).toEqual(['--jdk', plan.javaHome]);
    expect(readFileSync(log, 'utf8')).toBe('the engine ran the Spring architecture rules\n');
  });

  it('gives the exit status when the engine fails without a message', () => {
    const { plan, environment } = setup();
    const silent: EngineStart = () => ({ status: 4, stdout: '', stderr: '' });

    expect(springArchOnEngine(plan, environment, { run: silent })).toBe(true);
    expect(noticeIn(plan)).toEqual({
      ...SPRING_ARCH_NOTICE,
      reason: 'the engine failed: exit status 4',
      failed: true,
    });
  });

  it('passes the step time limit and removes the class path list when the run throws', () => {
    const { plan, environment } = setup();
    const seen: { timeoutMs: number | undefined; listed: string }[] = [];
    const throwing: EngineStart = (argumentList, options) => {
      seen.push({ timeoutMs: options.timeoutMs, listed: String(argumentList[6]) });
      throw new Error('spawn failed');
    };

    expect(() =>
      springArchOnEngine({ ...plan, timeoutMs: 1234 }, environment, { run: throwing }),
    ).toThrow('spawn failed');
    expect(seen.map(({ timeoutMs }) => timeoutMs)).toEqual([1234]);
    expect(existsSync(String(seen[0]?.listed))).toBe(false);
  });

  it('reads a plan file with and without role markers', () => {
    const plan = {
      output: '/r/spring-arch.json',
      main: ['/c/main'],
      unitTests: [],
      otherTests: ['/c/it'],
      classpath: ['/l/a.jar'],
      javaHome: '/jdk',
    };

    expect([
      springArchEnginePlanOf({ ...plan, roles: null }),
      springArchEnginePlanOf({ ...plan, roles: '/roles.txt' }),
    ]).toEqual([
      { ...plan, roles: undefined },
      { ...plan, roles: '/roles.txt' },
    ]);
  });
});
