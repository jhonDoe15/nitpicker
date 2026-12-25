import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import type { EngineLaunch, EngineRun } from '../../../../shared/engine/engine-run.mts';
import { fieldOf, listOf, parseJson, textOf, textsOf } from '../../../../shared/values/readers.mts';
import {
  CUSTOM_RULES_REPORT,
  CUSTOM_RULES_RUN,
  JAVA_CUSTOM_RULES_VARIABLE,
} from './custom-rules-engine.mts';
import { pmdAndCustomRulesOnEngine } from './pmd-and-custom-rules.mts';
import { engineSetup, loadsFine } from '../test-support/pmd-engine-setup.mts';

const projectWith = useTempProjects('nitpicker-pmd-custom-');
const DONE: EngineRun = { status: 0, stdout: '', stderr: '' };
const RULE = { file: 'r/a.yaml', id: 'no-a', language: 'java', severity: 'error', labels: [] };
const NO_FINDINGS = JSON.stringify({ schemaVersion: 1, findings: [], handBacks: [] });

type Engine = {
  readonly launch: EngineLaunch;
  readonly started: (readonly string[])[];
  readonly families: (readonly string[])[];
};

function writeReport(argumentList: readonly string[]): void {
  writeFileSync(argumentList[argumentList.indexOf('--out') + 1] ?? '', NO_FINDINGS);
}

function engineWriting(): Engine {
  const started: (readonly string[])[] = [];
  const families: (readonly string[])[] = [];
  const launch: EngineLaunch = (argumentList) => {
    started.push(argumentList);
    const at = argumentList.indexOf('java-module');
    if (at < 0) {
      writeReport(argumentList);
      return () => DONE;
    }
    const request = parseJson(readFileSync(argumentList[at + 1] ?? '', 'utf8'));
    for (const family of listOf(fieldOf(request, 'families'))) {
      const given = textsOf(fieldOf(family, 'arguments'));
      families.push(given);
      writeReport(given);
    }
    writeFileSync(
      textOf(fieldOf(request, 'handBack')),
      JSON.stringify({ command: 'java-module', families: [] }),
    );
    return () => DONE;
  };
  return { launch, started, families };
}

function inputs() {
  const { plan, environment } = engineSetup(projectWith);
  const root = path.dirname(plan.reportDir);
  const rules = path.join(root, 'custom-rules.json');
  mkdirSync(path.join(root, 'rules'), { recursive: true });
  writeFileSync(
    rules,
    JSON.stringify({ root, sources: [path.join(root, 'rules')], rules: [RULE] }),
  );
  return { plan, root, environment: { ...environment, [JAVA_CUSTOM_RULES_VARIABLE]: rules } };
}

type Setup = ReturnType<typeof inputs>;

function customArguments({ plan, root }: Setup): string[] {
  return [
    path.join(root, 'src', 'main'),
    path.join(root, 'src', 'test'),
    ...['--custom-rules', path.join(root, 'rules'), '--custom-rules-root', root],
    ...['--rules', 'custom/no-a', '--classpath', path.join(plan.reportDir, 'aux.txt')],
    ...['--jdk', plan.javaHome, '--out', path.join(plan.reportDir, CUSTOM_RULES_REPORT)],
  ];
}

function pmdArguments({ plan, root }: Setup): string[] {
  return [
    path.join(root, 'src', 'main'),
    path.join(root, 'src', 'test'),
    ...[
      '--rules',
      '_XPath,ReflectionOnPrivateMemberInTest,UnawaitedAsyncVerificationInTest,GitWithInheritedEnvironmentInTest,LiveScheduledJobInTest',
    ],
    ...['--classpath', path.join(plan.reportDir, 'aux.txt')],
    ...['--xpath-rules', path.join(plan.reportDir, 'pmd-engine-rules.json')],
    ...['--suppress-marker', 'NO-MARKER', '--jdk', plan.javaHome],
    ...['--out', path.join(plan.reportDir, 'pmd-engine-report.json')],
  ];
}

describe('pmdAndCustomRulesOnEngine', () => {
  it('sends the PMD pass and the custom rules to one java-module process', () => {
    const setup = inputs();
    const { plan, environment } = setup;
    const engine = engineWriting();

    pmdAndCustomRulesOnEngine({ pmd: plan, custom: plan }, environment, {
      launch: engine.launch,
      loadCheck: () => loadsFine(),
    });

    expect(
      engine.started.map((given) => given.filter((item) => !item.endsWith('request.json'))),
    ).toEqual([['--jdk', plan.javaHome, 'java-module']]);
    expect(engine.families).toEqual([customArguments(setup), pmdArguments(setup)]);
    expect(parseJson(readFileSync(path.join(plan.reportDir, CUSTOM_RULES_RUN), 'utf8'))).toEqual({
      rules: [{ ...RULE, types: false }],
    });
    expect(readFileSync(path.join(plan.reportDir, CUSTOM_RULES_REPORT), 'utf8')).toBe(NO_FINDINGS);
  });

  it('records the custom rules failure of a module and still runs the PMD pass', () => {
    const { plan, environment } = inputs();
    const failing: EngineLaunch = (argumentList) => {
      const alone = !argumentList.includes('java-module');
      if (alone && argumentList.includes('--custom-rules')) {
        return () => ({ status: 2, stdout: '', stderr: 'bad rule\n' });
      }
      writeReport(argumentList);
      return () => DONE;
    };

    const rulesets = pmdAndCustomRulesOnEngine({ pmd: plan, custom: plan }, environment, {
      launch: (argumentList, options) =>
        argumentList.includes('java-module')
          ? () => ({ status: 3, stdout: '', stderr: 'cannot start' })
          : failing(argumentList, options),
      loadCheck: () => loadsFine(),
    });

    expect(rulesets).toEqual([path.join(plan.reportDir, 'pmd-0-coded.xml')]);
    expect(parseJson(readFileSync(path.join(plan.reportDir, CUSTOM_RULES_RUN), 'utf8'))).toEqual({
      rules: [{ ...RULE, types: false }],
      failure: 'bad rule',
    });
  });

  it('runs the custom rules without a second process when the engine has no PMD rules to run', () => {
    const setup = inputs();
    const { plan, environment } = setup;
    const engine = engineWriting();

    pmdAndCustomRulesOnEngine({ pmd: { ...plan, rulesets: [] }, custom: plan }, environment, {
      launch: engine.launch,
      loadCheck: () => loadsFine(),
    });

    expect(engine.started).toEqual([['java', ...customArguments(setup)]]);
  });

  it('throws the failure of the custom rules, after the PMD pass has run', () => {
    const { plan, environment, root } = inputs();
    const engine = engineWriting();

    expect(() =>
      pmdAndCustomRulesOnEngine(
        { pmd: plan, custom: plan },
        { ...environment, [JAVA_CUSTOM_RULES_VARIABLE]: path.join(root, 'missing-rules.json') },
        { launch: engine.launch, loadCheck: () => loadsFine() },
      ),
    ).toThrow(/ENOENT/u);
  });
});
