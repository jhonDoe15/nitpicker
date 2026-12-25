import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { LoadCheck } from '../rulesets/engine/load/pmd-load-check.mts';
import { pmdSteps, type PmdEnginePlan } from '../rulesets/engine/pmd-engine.mts';
import { engineFolders } from './engine-writing.mts';
import { runSteps } from '../../../../shared/engine/module/engine-steps.mts';

export const XPATH = 'net.sourceforge.pmd.lang.rule.xpath.XPathRule';
export const HEAD = '<ruleset name="demo" xmlns="http://pmd.sourceforge.net/ruleset/2.0.0">';
export const FALLBACK = 'nitpicker: the engine did not run the PMD rules, PMD runs them: ';
export const UNUSED_SUPPRESSION =
  'net.sourceforge.pmd.lang.rule.impl.UnnecessaryPmdSuppressionRule';
export const UNUSED_SUPPRESSION_RULE =
  `<rule name="UnnecessaryWarningSuppression" language="java" class="${UNUSED_SUPPRESSION}"` +
  ' message="Unused suppression {0}."/>';
export const NO_FINDINGS = { findings: [], syntaxErrorFiles: [] };

export type Setup = {
  readonly plan: PmdEnginePlan;
  readonly environment: Record<string, string>;
};
export type Load = { readonly java: string; readonly argumentList: readonly string[] };

export function loadsFine(): { status: number; stdout: string; stderr: string } {
  return { status: 0, stdout: '', stderr: '' };
}

export function loadChecking(answer: { readonly status: number; readonly stderr: string }): {
  readonly check: LoadCheck;
  readonly calls: Load[];
} {
  const calls: Load[] = [];
  return {
    calls,
    check(java, argumentList) {
      calls.push({ java, argumentList });
      return { status: answer.status, stdout: '', stderr: answer.stderr };
    },
  };
}

export function logged(): {
  readonly lines: string[];
  readonly log: { write(text: string): void };
} {
  const lines: string[] = [];
  return { lines, log: { write: (text) => lines.push(text) } };
}

export function queryRule(name: string, { message = name, properties = '' } = {}): string {
  return (
    `<rule name="${name}" language="java" class="${XPATH}" message="${message}"><priority>1</priority>` +
    `<properties><property name="xpath"><value>//A</value></property>${properties}</properties></rule>`
  );
}

export function xpathRule(name: string): Readonly<Record<string, unknown>> {
  return {
    name,
    xpath: '//A',
    port: '',
    message: name,
    suppress: '',
    properties: {},
    include: [],
    vouch: false,
  };
}

export function engineSetup(
  projectWith: (files: Readonly<Record<string, string>>) => string,
): Setup {
  const root = projectWith({});
  const { reportDir, javaHome } = engineFolders(root);
  const main = path.join(root, 'main.xml');
  const tests = path.join(root, 'tests.xml');
  const project = path.join(root, 'project.xml');
  writeFileSync(
    main,
    `${HEAD}<exclude-pattern>\\Q${root}/src/test/\\E.*</exclude-pattern>${queryRule('Fast')}` +
      '<rule name="Coded" language="java" class="demo.Coded" message="coded"/></ruleset>',
  );
  writeFileSync(
    tests,
    `${HEAD}<exclude-pattern>\\Q${root}/src/main/\\E.*</exclude-pattern>${queryRule('FastTest')}</ruleset>`,
  );
  writeFileSync(project, `${HEAD}${queryRule('Theirs')}</ruleset>`);
  mkdirSync(path.join(root, 'src'), { recursive: true });
  return {
    plan: {
      reportDir,
      rulesets: [main, project, tests],
      project: [project],
      overlaid: [],
      pmdClasspath: ['/pmd-cli.jar', '/pmd-java.jar'],
      sources: [path.join(root, 'src/main'), path.join(root, 'src/test')],
      auxClasspath: path.join(reportDir, 'aux.txt'),
      pmdJar: path.join(root, 'pmd-java.jar'),
      javaHome,
      suppressMarker: 'NO-MARKER',
    },
    environment: { NITPICKER_ENGINE: process.execPath },
  };
}

export function engineProjectSetup(
  projectWith: (files: Readonly<Record<string, string>>) => string,
  projectRules: string,
): Setup {
  const { plan, environment } = engineSetup(projectWith);
  const root = path.dirname(plan.reportDir);
  const nitpicker = path.join(root, 'nitpicker.xml');
  const [project = ''] = plan.project;
  writeFileSync(nitpicker, `${HEAD}${queryRule('Fast')}${UNUSED_SUPPRESSION_RULE}</ruleset>`);
  writeFileSync(project, `${HEAD}${projectRules}</ruleset>`);
  return { plan: { ...plan, rulesets: [nitpicker, project] }, environment };
}

export function pmdRulesets(
  plan: PmdEnginePlan,
  environment: Parameters<typeof pmdSteps>[1],
  hooks: NonNullable<Parameters<typeof pmdSteps>[2]> = {},
): string[] {
  return runSteps(pmdSteps(plan, environment, hooks), hooks.run);
}
