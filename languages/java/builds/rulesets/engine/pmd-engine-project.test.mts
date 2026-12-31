import { contextMarkRules } from './marks/context-marks.mts';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import {
  engineNoticeMessage,
  NO_ENGINE_REASON,
} from '../../../../../shared/engine/notices/engine-notices.mts';
import { fieldOf, listOf, parseJson } from '../../../../../shared/values/readers.mts';
import { ENGINE_LOG, ENGINE_ONLY_STEP, ENGINE_SARIF } from './report/engine-reports.mts';
import { ENGINE_FALLBACK } from './pmd-fallback.mts';
import { engineWriting, type Started } from '../../test-support/engine-writing.mts';
import {
  engineProjectSetup,
  FALLBACK,
  HEAD,
  loadChecking,
  loadsFine,
  logged,
  NO_FINDINGS,
  queryRule,
  UNUSED_SUPPRESSION,
  xpathRule,
  type Setup,
  pmdRulesets,
} from '../../test-support/pmd-engine-setup.mts';

const projectWith = useTempProjects('nitpicker-pmd-engine-project-');

function fallbackLine(reportDir: string): string[] {
  const file = path.join(reportDir, ENGINE_FALLBACK);
  return existsSync(file) ? [readFileSync(file, 'utf8')] : [];
}

function rulesOfTheCall(reportDir: string): unknown {
  return parseJson(readFileSync(path.join(reportDir, 'pmd-engine-rules.json'), 'utf8'));
}

function noticeIn(reportDir: string): unknown {
  return parseJson(
    readFileSync(path.join(reportDir, 'engine-notice-pmd-engine-only.json'), 'utf8'),
  );
}

function reportedRules(reportDir: string): unknown[] {
  const sarif = parseJson(readFileSync(path.join(reportDir, ENGINE_SARIF), 'utf8'));
  return listOf(fieldOf(sarif, 'runs'))
    .flatMap((run) => listOf(fieldOf(run, 'results')))
    .map((result) => fieldOf(result, 'ruleId'));
}

function projectSetup(projectRules: string): Setup {
  return engineProjectSetup(projectWith, projectRules);
}

function projectRulesFor(file: string): Readonly<Record<string, readonly [string, string]>> {
  const message = (name: string, text: string) => queryRule(name, { message: text });
  return {
    unresolvable: [
      '<rule ref="custom/rules.xml"/>',
      `the project ruleset ${file} cannot be split: cannot tell where the PMD ruleset custom/rules.xml is`,
    ],
    format: [message('Fmt', `a \${b}`), `Fmt of ${file} stays on PMD (its message uses \${...})`],
    double: [
      queryRule('Weighted', {
        properties: '<property name="weight" type="Double" value="1.5"/>',
      }),
      `Weighted of ${file} stays on PMD (its property weight has no type the engine is tested on)`,
    ],
    java: [
      '<rule name="Coded" language="java" class="demo.Coded" message="coded"/>',
      `Coded of ${file} stays on PMD (the engine does not run it)`,
    ],
    several: [
      `${message('Fmt', `a \${b}`)}<rule name="Coded" language="java" class="demo.Coded" message="coded"/>`,
      `Fmt of ${file} stays on PMD (its message uses \${...}) and 1 more`,
    ],
  };
}

describe('pmdRulesets with a project ruleset', () => {
  it('answers the rules of a project ruleset on the engine and leaves PMD nothing to run', () => {
    const { plan, environment } = projectSetup(queryRule('Theirs'));
    const [, project = ''] = plan.rulesets;
    const started: Started[] = [];
    const loading = loadChecking({ status: 0, stderr: '' });
    writeFileSync(path.join(plan.reportDir, ENGINE_FALLBACK), 'left by an earlier run\n');

    const rulesets = pmdRulesets(plan, environment, {
      run: engineWriting(NO_FINDINGS, started),
      loadCheck: loading.check,
    });

    expect(rulesets).toEqual([]);
    expect(fallbackLine(plan.reportDir)).toEqual([]);
    expect(loading.calls.map(({ argumentList }) => argumentList.at(-3))).toEqual([project]);
    expect(
      parseJson(readFileSync(path.join(plan.reportDir, 'pmd-engine-rules.json'), 'utf8')),
    ).toEqual([
      { ...xpathRule('Fast'), exclude: [] },
      {
        name: 'UnnecessaryWarningSuppression',
        xpath: '',
        port: UNUSED_SUPPRESSION,
        message: 'Unused suppression {0}.',
        suppress: '',
        properties: {},
        include: [],
        exclude: [],
        vouch: false,
      },
      { ...xpathRule('Theirs'), exclude: [], vouch: true },
      ...contextMarkRules(),
    ]);
    expect(existsSync(path.join(plan.reportDir, ENGINE_SARIF))).toBe(true);
  });

  it('leaves every rule to PMD when the engine is off and the project ruleset keeps them there, with a notice for the rules PMD lacks', () => {
    const { plan } = projectSetup('');
    const [project = ''] = plan.project;
    writeFileSync(project, `${HEAD}<rule ref="custom/rules.xml"/></ruleset>`);
    const { lines, log } = logged();

    const rulesets = pmdRulesets(
      plan,
      { NITPICKER_ENGINE: 'off' },
      { run: engineWriting(NO_FINDINGS, []), loadCheck: loadsFine, log },
    );

    expect(rulesets).toEqual(plan.rulesets);
    expect(lines).toEqual([]);
    expect(noticeIn(plan.reportDir)).toEqual({
      ...ENGINE_ONLY_STEP,
      reason: NO_ENGINE_REASON,
      failed: false,
    });
  });

  it.each(['unresolvable', 'format', 'double', 'java', 'several'])(
    'leaves every rule to PMD and says why when the project ruleset is %s',
    (variant) => {
      const { plan, environment } = projectSetup('');
      const [project = ''] = plan.project;
      const [rules = '', reason = ''] = projectRulesFor(project)[variant] ?? [];
      writeFileSync(project, `${HEAD}${rules}</ruleset>`);
      const started: Started[] = [];
      const loading = loadChecking({ status: 0, stderr: '' });
      const { lines, log } = logged();

      const rulesets = pmdRulesets(plan, environment, {
        run: engineWriting(NO_FINDINGS, started),
        loadCheck: loading.check,
        log,
      });

      expect(rulesets).toEqual(plan.rulesets);
      expect(started).toHaveLength(1);
      expect(rulesOfTheCall(plan.reportDir)).toEqual(contextMarkRules());
      expect(loading.calls).toEqual([]);
      expect(reportedRules(plan.reportDir)).toEqual([]);
      expect(lines).toEqual([`${FALLBACK}${reason}\n`]);
      expect(fallbackLine(plan.reportDir)).toEqual(lines);
    },
  );

  it.each([
    [
      'PMD rejects a ruleset',
      {
        status: 1,
        stderr: '[main] INFO a\n[main] ERROR net.sourceforge.pmd.cli - Cannot load ruleset\n',
      },
      '[main] ERROR net.sourceforge.pmd.cli - Cannot load ruleset',
    ],
    ['PMD ends without saying why', { status: 3, stderr: '' }, 'exit status 3'],
  ])('leaves every rule PMD has to PMD when %s', (_case, answer, line) => {
    const { plan, environment } = projectSetup(queryRule('Theirs'));
    const [, project = ''] = plan.rulesets;
    const started: Started[] = [];
    const { lines, log } = logged();

    const rulesets = pmdRulesets(plan, environment, {
      run: engineWriting(NO_FINDINGS, started),
      loadCheck: loadChecking(answer).check,
      log,
    });

    expect(rulesets).toEqual(plan.rulesets);
    expect(started).toHaveLength(1);
    expect(rulesOfTheCall(plan.reportDir)).toEqual(contextMarkRules());
    expect(lines).toEqual([`${FALLBACK}PMD does not load ${project}: ${line}\n`]);
    expect(fallbackLine(plan.reportDir)).toEqual(lines);
  });

  it.each([
    ['one rule', ['Theirs'], 'Theirs'],
    ['five rules', ['A', 'B', 'C', 'D', 'E'], 'A, B, C and 2 more'],
  ])(
    'keeps only the rules PMD lacks from the engine when the engine hands back %s',
    (_case, names, said) => {
      const { plan, environment } = projectSetup(queryRule('Theirs'));
      const file = path.join(path.dirname(plan.reportDir), 'src/main/A.java');
      const started: Started[] = [];
      const { lines, log } = logged();
      const findings = [
        { file, rule: 'Fast', line: 1, column: 1, message: 'Fast' },
        { file, rule: '!Fast', line: 0, column: 0, message: 'failed' },
        { file, rule: 'ThreadLocalNeverRemoved', line: 4, column: 1, message: 'x' },
        { file, rule: '!SelfBuiltClient', line: 0, column: 0, message: 'failed' },
        ...names.map((name) => ({ file, rule: '_HandBack', line: 0, column: 0, message: name })),
        ...names.map((name) => ({
          file: `${file}2`,
          rule: '_HandBack',
          line: 0,
          column: 0,
          message: name,
        })),
      ];

      const rulesets = pmdRulesets(plan, environment, {
        run: engineWriting({ findings, unparsed: [] }, started),
        loadCheck: loadsFine,
        log,
      });

      expect(rulesets).toEqual(plan.rulesets);
      expect(started).toHaveLength(1);
      expect(reportedRules(plan.reportDir)).toEqual(['ThreadLocalNeverRemoved']);
      expect(readFileSync(path.join(plan.reportDir, ENGINE_LOG), 'utf8')).toBe(
        `Exception applying rule SelfBuiltClient on file ${file}, continuing with next rule\n`,
      );
      expect(lines).toEqual([`${FALLBACK}the engine handed back ${said}\n`]);
      expect(fallbackLine(plan.reportDir)).toEqual(lines);
    },
  );

  it('reports the rules PMD lacks, and says so when they fail', () => {
    const { plan, environment } = projectSetup('<rule ref="custom/rules.xml"/>');
    const file = path.join(path.dirname(plan.reportDir), 'src/main/A.java');
    const findings = [{ file, rule: 'ThreadLocalNeverRemoved', line: 4, column: 38, message: 'x' }];

    pmdRulesets(plan, environment, { run: engineWriting({ findings }), loadCheck: loadsFine });

    expect(reportedRules(plan.reportDir)).toEqual(['ThreadLocalNeverRemoved']);

    const failing = () => ({ status: 2, stdout: '', stderr: 'no' });

    expect(pmdRulesets(plan, environment, { run: failing, loadCheck: loadsFine })).toEqual(
      plan.rulesets,
    );
    expect(existsSync(path.join(plan.reportDir, ENGINE_SARIF))).toBe(false);
    expect(noticeIn(plan.reportDir)).toEqual({
      ...ENGINE_ONLY_STEP,
      reason: 'the engine failed: no',
      failed: true,
    });
  });

  it('leaves a rule of the project that shares its name with one PMD lacks to PMD', () => {
    const { plan, environment } = projectSetup(queryRule('ThreadLocalNeverRemoved'));
    const file = path.join(path.dirname(plan.reportDir), 'src/main/A.java');
    const row = { file, line: 1, column: 1, message: 'x' };
    const findings = [
      { ...row, rule: 'ThreadLocalNeverRemoved' },
      { ...row, rule: '_HandBack', message: 'Fast' },
    ];

    pmdRulesets(plan, environment, { run: engineWriting({ findings }), loadCheck: loadsFine });

    expect(reportedRules(plan.reportDir)).toEqual([]);
  });

  it('starts nothing for a module without rulesets', () => {
    const { plan, environment } = projectSetup('');
    const started: Started[] = [];

    expect(
      pmdRulesets({ ...plan, rulesets: [] }, environment, {
        run: engineWriting(NO_FINDINGS, started),
      }),
    ).toEqual([]);
    expect(started).toEqual([]);
  });

  it('still runs the rules PMD lacks when the rulesets cannot be prepared', () => {
    const { plan, environment } = projectSetup(queryRule('Theirs'));
    const { lines, log } = logged();
    const loadCheck = () => {
      throw new Error('no space left');
    };

    const rulesets = pmdRulesets(plan, environment, {
      run: engineWriting(NO_FINDINGS),
      loadCheck,
      log,
    });

    expect(rulesets).toEqual(plan.rulesets);
    expect(rulesOfTheCall(plan.reportDir)).toEqual(contextMarkRules());
    expect(lines).toEqual([`${FALLBACK}no space left\n`]);
  });

  it('names the rules PMD lacks and what to do in the notice', () => {
    const message = engineNoticeMessage({ ...ENGINE_ONLY_STEP, reason: 'why', failed: false });

    expect(message).toBe(
      `The Java rules that only the engine has (${[
        ...['ReflectionOnPrivateMemberInTest', 'UnawaitedAsyncVerificationInTest'],
        ...['GitWithInheritedEnvironmentInTest', 'LiveScheduledJobInTest'],
        ...['ThreadLocalNeverRemoved', 'BypassedCollaborator', 'HttpClientWithoutBootBuilder'],
        ...['SelfBuiltClient', 'HandBuiltBean', 'SpringSecurityShadowedMatcher'],
        ...['ConfigurationPropertiesNotValidated', 'NestedConstraintsNotCascaded'],
        ...['ValidationProviderMissing', 'ServiceConstraintsNotValidated'],
      ].join(', ')}) did not run: why. ` +
        'PMD has no such rules; install or fix the engine to check them.',
    );
  });

  it('sends only a file the engine could not parse to PMD, whatever the engine handed back there', () => {
    const { plan, environment } = projectSetup(queryRule('Theirs'));
    const [, project = ''] = plan.rulesets;
    const root = path.dirname(plan.reportDir);
    const parsed = path.join(root, 'src/main/A.java');
    const broken = path.join(root, 'src/main/Broken.java');
    const findings = [
      { file: parsed, rule: 'Theirs', line: 2, column: 3, message: 'Theirs' },
      { file: broken, rule: '_HandBack', line: 0, column: 0, message: 'Theirs' },
    ];
    const { lines, log } = logged();

    const rulesets = pmdRulesets(plan, environment, {
      run: engineWriting({ findings, unparsed: [broken] }, []),
      loadCheck: loadsFine,
      log,
    });

    expect(rulesets).toEqual(
      ['pmd-0-unparsed.xml', 'pmd-1-unparsed.xml'].map((file) => path.join(plan.reportDir, file)),
    );
    expect(readFileSync(rulesets[1] ?? '', 'utf8')).toBe(
      [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<ruleset name="demo-unparsed" xmlns="http://pmd.sourceforge.net/ruleset/2.0.0">',
        '  <description>demo-unparsed</description>',
        '  <exclude-pattern>.*</exclude-pattern>',
        `  <include-pattern>\\Q${broken}\\E</include-pattern>`,
        `  <rule ref="${project}/Theirs"/>`,
        '</ruleset>',
        '',
      ].join('\n'),
    );
    const sarif = readFileSync(path.join(plan.reportDir, ENGINE_SARIF), 'utf8');
    const location = {
      physicalLocation: {
        artifactLocation: { uri: `file://${parsed}` },
        region: { startLine: 2, startColumn: 3 },
      },
    };
    expect(sarif).toBe(
      JSON.stringify({
        version: '2.1.0',
        runs: [
          {
            tool: { driver: { name: 'PMD', rules: [] } },
            results: [
              {
                ruleId: 'Theirs',
                message: { text: 'Theirs' },
                level: 'error',
                locations: [location],
              },
            ],
          },
        ],
      }),
    );
    expect(lines).toEqual([]);
  });
});
