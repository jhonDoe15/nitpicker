import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import type {
  EngineEnvironment,
  EngineLaunch,
  EngineRun,
} from '../../../../shared/engine/engine-run.mts';
import type { EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import { moduleLaunch } from '../../../../shared/engine/module/module-launch.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import {
  CUSTOM_RULES_REPORT,
  CUSTOM_RULES_RUN,
  customRulesOnEngine,
  JAVA_CUSTOM_RULES_VARIABLE,
  pmdWithCustomRules,
} from './custom-rules-engine.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-java-custom-engine-'));
const rulesFile = path.join(root, 'rules.json');
const RULE = { file: 'r/a.yaml', id: 'no-a', language: 'java', severity: 'error', labels: [] };
writeFileSync(
  rulesFile,
  JSON.stringify({ root: '/project', sources: ['/project/.nitpicker/rules'], rules: [RULE] }),
);

const emptyRulesFile = path.join(root, 'no-rules.json');
writeFileSync(emptyRulesFile, JSON.stringify({ root: '/project', sources: [], rules: [] }));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function reportDir(): string {
  return mkdtempSync(path.join(root, 'report-'));
}

function planOf(directory: string, sources: readonly string[] = ['/project/src/main/java']) {
  return { reportDir: directory, sources, auxClasspath: '/aux.txt', javaHome: '/jdk' };
}

const ENVIRONMENT = { NITPICKER_ENGINE: process.execPath, [JAVA_CUSTOM_RULES_VARIABLE]: rulesFile };

describe('the java custom rules in the lint step', () => {
  it('runs the engine on the module sources with its classpath, the rule files and the project root', () => {
    const directory = reportDir();
    const calls: (readonly string[])[] = [];
    customRulesOnEngine(planOf(directory), ENVIRONMENT, (argumentList) => {
      calls.push(argumentList);
      return { status: 0, stdout: '', stderr: '' };
    });

    expect(calls).toEqual([
      [
        '--rules',
        'custom/no-a',
        '/project/src/main/java',
        '--custom-rules',
        '/project/.nitpicker/rules',
        '--custom-rules-root',
        '/project',
        '--classpath',
        '/aux.txt',
        '--jdk',
        '/jdk',
        '--out',
        path.join(directory, CUSTOM_RULES_REPORT),
      ],
    ]);
    expect(JSON.parse(readFileSync(path.join(directory, CUSTOM_RULES_RUN), 'utf8'))).toEqual({
      rules: [{ ...RULE, types: false }],
    });
  });

  it('records why the engine failed', () => {
    const directory = reportDir();
    customRulesOnEngine(planOf(directory), ENVIRONMENT, () => ({
      status: 2,
      stdout: '',
      stderr: 'bad classpath\n',
    }));

    expect(JSON.parse(readFileSync(path.join(directory, CUSTOM_RULES_RUN), 'utf8'))).toEqual({
      rules: [{ ...RULE, types: false }],
      failure: 'bad classpath',
    });
  });

  it('names the exit status when the engine fails without a message', () => {
    const directory = reportDir();
    customRulesOnEngine(planOf(directory), ENVIRONMENT, () => ({
      status: 3,
      stdout: '',
      stderr: ' \n',
    }));

    expect(JSON.parse(readFileSync(path.join(directory, CUSTOM_RULES_RUN), 'utf8'))).toEqual({
      rules: [{ ...RULE, types: false }],
      failure: 'exit status 3',
    });
  });

  it.each([
    ['no rules are handed over', { NITPICKER_ENGINE: process.execPath }, undefined],
    ['the engine is off', { ...ENVIRONMENT, NITPICKER_ENGINE: 'off' }, undefined],
    ['the module has no sources', ENVIRONMENT, []],
    [
      'the rules file lists no rule',
      { ...ENVIRONMENT, [JAVA_CUSTOM_RULES_VARIABLE]: emptyRulesFile },
      undefined,
    ],
  ])('runs nothing and clears an old run when %s', (_, environment, sources) => {
    const directory = reportDir();
    writeFileSync(path.join(directory, CUSTOM_RULES_RUN), '{}');
    customRulesOnEngine(planOf(directory, sources), environment, () => {
      throw new Error('the engine ran');
    });

    expect(existsSync(path.join(directory, CUSTOM_RULES_RUN))).toBe(false);
  });
});

const DONE: EngineRun = { status: 0, stdout: '', stderr: '' };
const PMD_ARGUMENTS = ['--rules', '_XPath', '/project/src/main/java', '--xpath-rules', 'x.json'];

type Seen = { readonly argumentList: readonly string[]; readonly families: number };

function recordingLaunch(seen: Seen[]): EngineLaunch {
  return moduleLaunch((argumentList) => {
    const at = argumentList.indexOf('java-module');
    const request: unknown =
      at < 0 ? undefined : parseJson(readFileSync(argumentList[at + 1] ?? '', 'utf8'));
    seen.push({ argumentList, families: listOf(fieldOf(request, 'families')).length });
    if (request !== undefined) {
      const handBack = textOf(fieldOf(request, 'handBack'));
      writeFileSync(handBack, JSON.stringify({ command: 'java-module', families: [] }));
    }
    return () => DONE;
  });
}

function* pmdFamily(
  environment: EngineEnvironment,
  { onEngine = true, fails = false } = {},
): EngineSteps<readonly string[]> {
  if (onEngine) {
    yield {
      argumentList: [...PMD_ARGUMENTS, '--jdk', '/jdk'],
      binary: process.execPath,
      environment,
    };
  }
  if (fails) {
    throw new Error('the PMD family failed');
  }
  return ['/project/pmd.xml'];
}

describe('the java custom rules beside the PMD pass', () => {
  it('sends both engine calls to one java-module request with two families', () => {
    const seen: Seen[] = [];
    const rulesets = pmdWithCustomRules(planOf(reportDir()), ENVIRONMENT, {
      steps: pmdFamily(ENVIRONMENT),
      launch: recordingLaunch(seen),
    });

    expect(rulesets).toEqual(['/project/pmd.xml']);
    expect(seen.map(({ argumentList, families }) => [argumentList.at(-2), families])).toEqual([
      ['java-module', 2],
    ]);
  });

  it('runs the PMD call alone, as before, when there are no custom rules', () => {
    const seen: Seen[] = [];
    const environment = { NITPICKER_ENGINE: process.execPath };
    pmdWithCustomRules(planOf(reportDir()), environment, {
      steps: pmdFamily(environment),
      launch: recordingLaunch(seen),
    });

    expect(seen).toEqual([{ argumentList: [...PMD_ARGUMENTS, '--jdk', '/jdk'], families: 0 }]);
  });

  it('runs the custom rules call alone when PMD makes no engine call', () => {
    const seen: Seen[] = [];
    const directory = reportDir();
    pmdWithCustomRules(planOf(directory), ENVIRONMENT, {
      steps: pmdFamily(ENVIRONMENT, { onEngine: false }),
      launch: recordingLaunch(seen),
    });

    expect(seen.map(({ argumentList }) => argumentList.at(-1))).toEqual([
      path.join(directory, CUSTOM_RULES_REPORT),
    ]);
    expect(existsSync(path.join(directory, CUSTOM_RULES_RUN))).toBe(true);
  });

  it('keeps the custom rules run when the PMD family fails, and then throws its error', () => {
    const directory = reportDir();
    expect(() =>
      pmdWithCustomRules(planOf(directory), ENVIRONMENT, {
        steps: pmdFamily(ENVIRONMENT, { fails: true }),
        launch: recordingLaunch([]),
      }),
    ).toThrow('the PMD family failed');
    expect(existsSync(path.join(directory, CUSTOM_RULES_RUN))).toBe(true);
  });
});
