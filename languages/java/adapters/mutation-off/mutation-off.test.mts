import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { applyDisable, describeDisableCascade } from '../../../../core/configuration/config.mts';
import { parseRunnerArguments } from '../../../../core/tooling/runner-arguments.mts';
import { gradleStages } from '../gradle-wrapper/gradle-stages.mts';
import { readOptions } from '../options/java-read-options.mts';
import { createJavaAnalyzer } from '../java-analyzer.mts';
import { comparisonMutationPlan } from '../../builds/change-scope/mutation-plan.mts';
import { withoutPitTools as untypedWithoutPitTools } from '../../maven/quick/maven-quick.mts';
import { configureRunnerAnalyzer } from '../../../../core/tooling/runner-language/configure/configure-runner.mts';
import { JAVA_CONFIGURATION } from '../java-policy.mts';

const withoutPitTools: (
  tools: Record<string, unknown[]>,
  options: { readonly mutationOff: boolean },
) => Record<string, unknown[]> = untypedWithoutPitTools;

const HYGIENE = { name: 'hygiene' };
const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('"disable": ["mutation"] with the java and kotlin presets', () => {
  it.each([false, true])('keeps the analyzer and accepts the name (kotlin: %s)', (kotlin) => {
    const analyzer = createJavaAnalyzer({ kotlin });
    const kept = applyDisable([analyzer, HYGIENE], { disable: ['mutation'] });

    expect(kept.map(({ name }) => name)).toEqual([analyzer.name, 'hygiene']);
  });

  it('still rejects a name that is neither an analyzer nor a part', () => {
    expect(() => applyDisable([createJavaAnalyzer(), HYGIENE], { disable: ['pit'] })).toThrow(
      /"disable" names unknown analyzers: pit/,
    );
    expect(() => applyDisable([HYGIENE], { disable: ['mutation'] })).toThrow(/unknown analyzers/);
  });

  it('says on the console that the config turned mutation off', () => {
    expect(
      describeDisableCascade([createJavaAnalyzer(), HYGIENE], { disable: ['mutation'] }),
    ).toEqual([
      'mutation is turned off by "disable", so java does not run it on the base or the head',
    ]);
  });

  it('adds --mutation off to the runner, in the configuration hash', () => {
    const analyzer = createJavaAnalyzer();
    const off = configureRunnerAnalyzer(analyzer, { mutationOff: true }, JAVA_CONFIGURATION);
    const { args } = off.createInvocation({ projectRoot: '.', toolRoot: '.' });

    expect(args.slice(args.indexOf('--mutation'), args.indexOf('--mutation') + 2)).toEqual([
      '--mutation',
      'off',
    ]);
    expect(off.configurationHash).not.toBe(analyzer.configurationHash);
    expect(
      parseRunnerArguments(['--project-root', '.', '--mutation', 'off']).policy['mutationOff'],
    ).toBe(true);
    expect(parseRunnerArguments(['--project-root', '.']).policy['mutationOff']).toBeUndefined();
    expect(() => parseRunnerArguments(['--project-root', '.', '--mutation', 'on'])).toThrow(
      /--mutation must be: off/,
    );
  });

  it('reaches Gradle as a property and Maven as a tool set without PIT', () => {
    const projectRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-mutation-off-'));
    roots.push(projectRoot);
    const [stage] = gradleStages([], {
      projectRoot,
      initScript: 'init.gradle',
      policy: { mutationOff: true },
      testsSkipped: false,
      directory: path.join(projectRoot, 'gradle'),
    });
    const tools = {
      jacoco: [],
      pit: [],
      'pit-junit5': [],
      'pit-testng': [],
      'launcher-1.10.0': [],
      archunit: [],
    };

    expect(stage?.().filter((argument) => argument.startsWith('-Pnitpicker.mutation'))).toEqual([
      '-Pnitpicker.mutation=off',
    ]);
    expect(Object.keys(withoutPitTools(tools, { mutationOff: true }))).toEqual([
      'jacoco',
      'archunit',
    ]);
    expect(withoutPitTools(tools, { mutationOff: false })).toBe(tools);
    expect(readOptions({ mutationOff: true })['mutationOff']).toBe(true);
  });

  it('reads the never-returns list only when it is a list', () => {
    expect(readOptions({ neverReturns: ['fail'] })['neverReturns']).toEqual(['fail']);
    expect(readOptions({ neverReturns: 'fail' })['neverReturns']).toEqual([]);
  });

  it('plans no mutation of the changed code', () => {
    expect(comparisonMutationPlan('/p', { mutationOff: true, baselineRoot: '/q' })).toBeUndefined();
  });
});
