import { contextMarkRules } from './marks/context-marks.mts';
import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { parseJson } from '../../../../../shared/values/readers.mts';
import {
  ENGINE_LOG,
  ENGINE_SARIF,
  THREAD_LOCAL_RULE,
  enginePlanOf,
  pmdRulesetsWithEngine,
} from './pmd-engine.mts';
import { engineWriting, type Started } from '../../test-support/engine-writing.mts';
import {
  engineProjectSetup,
  engineSetup,
  FALLBACK,
  HEAD,
  loadChecking,
  loadsFine,
  logged,
  NO_FINDINGS,
  queryRule,
  UNUSED_SUPPRESSION_RULE,
  XPATH,
  xpathRule,
  type Setup,
} from '../../test-support/pmd-engine-setup.mts';

const projectWith = useTempProjects('nitpicker-pmd-engine-');

function setup(): Setup {
  return engineSetup(projectWith);
}

function renderedXml(name: string, lines: readonly string[]): string {
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    `<ruleset name="${name}" xmlns="http://pmd.sourceforge.net/ruleset/2.0.0">`,
    `  <description>${name}</description>`,
    ...lines.map((line) => `  ${line}`),
    '</ruleset>',
    '',
  ].join('\n');
}

describe('pmdRulesetsWithEngine', () => {
  it('runs the XPath rules on the engine and leaves PMD the rules it implements itself', () => {
    const { plan, environment } = setup();
    const root = path.dirname(plan.reportDir);
    const file = path.join(root, 'src/main/A.java');
    const started: Started[] = [];

    const loading = loadChecking({ status: 0, stderr: '' });

    const rulesets = pmdRulesetsWithEngine(plan, environment, {
      run: engineWriting(
        {
          findings: [
            { file, rule: 'Fast', line: 3, column: 5, message: 'Fast' },
            { file, rule: '!Fast', line: 0, column: 0, message: 'failed' },
          ],
          syntaxErrorFiles: [],
        },
        started,
      ),
      loadCheck: loading.check,
    });
    console.log(
      'PROBE-RULES',
      readFileSync(path.join(plan.reportDir, 'pmd-engine-rules.json'), 'utf8'),
    );
    console.log(
      'PROBE-CODED',
      JSON.stringify(readFileSync(path.join(plan.reportDir, 'pmd-0-coded.xml'), 'utf8')),
    );

    expect(rulesets).toEqual([path.join(plan.reportDir, 'pmd-0-coded.xml')]);
    expect(loading.calls).toEqual([
      {
        java: path.join(plan.javaHome, 'bin', 'java'),
        argumentList: [
          ...['-cp', '/pmd-cli.jar:/pmd-java.jar', 'net.sourceforge.pmd.cli.PmdCli', 'check'],
          ...['--no-cache', '--no-progress', '--format', 'text'],
          ...['--report-file', path.join(plan.reportDir, 'pmd-load-check.txt')],
          ...['--rulesets', plan.rulesets[1] ?? ''],
          ...['--file-list', path.join(plan.reportDir, 'pmd-load-check-files.txt')],
        ],
      },
    ]);
    expect(existsSync(path.join(plan.reportDir, 'pmd-load-check.txt'))).toBe(false);
    expect(existsSync(path.join(plan.reportDir, 'pmd-load-check-files.txt'))).toBe(false);
    expect(started[0]?.argumentList).toEqual([
      ...plan.sources,
      '--rules',
      '_XPath',
      '--classpath',
      plan.auxClasspath,
      ...['--xpath-rules', path.join(plan.reportDir, 'pmd-engine-rules.json')],
      ...['--suppress-marker', 'NO-MARKER', '--jdk', plan.javaHome],
      '--out',
      path.join(plan.reportDir, 'pmd-engine-report.json'),
    ]);
    expect(started[0]?.environment).toStrictEqual(environment);
    expect(
      parseJson(readFileSync(path.join(plan.reportDir, 'pmd-engine-rules.json'), 'utf8')),
    ).toEqual([
      { ...xpathRule('Fast'), exclude: [`${root}/src/test/.*`] },
      { ...xpathRule('Theirs'), exclude: [], vouch: true },
      { ...xpathRule('FastTest'), exclude: [`${root}/src/main/.*`] },
      ...contextMarkRules(),
    ]);
    expect(parseJson(readFileSync(path.join(plan.reportDir, ENGINE_SARIF), 'utf8'))).toEqual({
      version: '2.1.0',
      runs: [
        {
          tool: { driver: { name: 'PMD', rules: [] } },
          results: [
            {
              ruleId: 'Fast',
              message: { text: 'Fast' },
              level: 'error',
              locations: [
                {
                  physicalLocation: {
                    artifactLocation: { uri: `file://${file}` },
                    region: { startLine: 3, startColumn: 5 },
                  },
                },
              ],
            },
          ],
        },
      ],
    });
    expect(readFileSync(path.join(plan.reportDir, ENGINE_LOG), 'utf8')).toBe(
      `Exception applying rule Fast on file ${file}, continuing with next rule\n`,
    );
    expect(readFileSync(path.join(plan.reportDir, 'pmd-0-coded.xml'), 'utf8')).toBe(
      renderedXml('demo', [
        `<exclude-pattern>\\Q${root}/src/test/\\E.*</exclude-pattern>`,
        `<rule ref="${plan.rulesets[0] ?? ''}/Coded"/>`,
      ]),
    );
  });

  it('runs ThreadLocalNeverRemoved over the main sources in the same engine call', () => {
    const { plan, environment } = setup();
    const root = path.dirname(plan.reportDir);
    const file = path.join(root, 'src/main/Holder.java');
    const mainSources = [path.join(root, 'src/main'), path.join(root, 'src/generated')];
    const started: Started[] = [];

    pmdRulesetsWithEngine({ ...plan, mainSources }, environment, {
      run: engineWriting(
        {
          findings: [{ file, rule: THREAD_LOCAL_RULE, line: 4, column: 38, message: 'x' }],
          syntaxErrorFiles: [],
        },
        started,
      ),
      loadCheck: loadsFine,
    });

    const argumentList = started[0]?.argumentList ?? [];
    expect(argumentList.slice(plan.sources.length, plan.sources.length + 4)).toEqual([
      ...['--rules', `_XPath,${THREAD_LOCAL_RULE}`],
      ...['--main-roots', mainSources.join(path.delimiter)],
    ]);
    const sarif = parseJson(readFileSync(path.join(plan.reportDir, ENGINE_SARIF), 'utf8'));
    expect(sarif).toEqual({
      version: '2.1.0',
      runs: [
        {
          tool: { driver: { name: 'PMD', rules: [] } },
          results: [
            {
              ruleId: THREAD_LOCAL_RULE,
              message: { text: 'x' },
              level: 'warning',
              locations: [
                {
                  physicalLocation: {
                    artifactLocation: { uri: pathToFileURL(file).href },
                    region: { startLine: 4, startColumn: 38 },
                  },
                },
              ],
            },
          ],
        },
      ],
    });
  });

  it('hands a file the engine could not parse back to PMD, with the rules that cover it', () => {
    const { plan, environment } = setup();
    const root = path.dirname(plan.reportDir);
    const broken = path.join(root, 'src/test/Broken.java');

    const rulesets = pmdRulesetsWithEngine(plan, environment, {
      run: engineWriting({
        findings: [{ file: broken, rule: 'FastTest', line: 1, column: 1, message: 'FastTest' }],
        syntaxErrorFiles: [broken],
      }),
      loadCheck: loadsFine,
    });

    expect(rulesets).toEqual([
      path.join(plan.reportDir, 'pmd-0-coded.xml'),
      path.join(plan.reportDir, 'pmd-1-unparsed.xml'),
      path.join(plan.reportDir, 'pmd-2-unparsed.xml'),
    ]);
    expect(readFileSync(path.join(plan.reportDir, 'pmd-1-unparsed.xml'), 'utf8')).toBe(
      renderedXml('demo-unparsed', [
        '<exclude-pattern>.*</exclude-pattern>',
        `<include-pattern>\\Q${broken}\\E</include-pattern>`,
        `<rule ref="${plan.rulesets[1] ?? ''}/Theirs"/>`,
      ]),
    );
    const again = readFileSync(path.join(plan.reportDir, 'pmd-2-unparsed.xml'), 'utf8');
    expect(again).toBe(
      renderedXml('demo-unparsed', [
        '<exclude-pattern>.*</exclude-pattern>',
        `<include-pattern>\\Q${broken}\\E</include-pattern>`,
        `<rule ref="${plan.rulesets[2] ?? ''}/FastTest"/>`,
      ]),
    );
    expect(parseJson(readFileSync(path.join(plan.reportDir, ENGINE_SARIF), 'utf8'))).toEqual({
      version: '2.1.0',
      runs: [{ tool: { driver: { name: 'PMD', rules: [] } }, results: [] }],
    });
  });

  it('leaves every rule to PMD when the engine is off, fails or has no JDK classes to read', () => {
    const { plan, environment } = setup();
    const failing = () => ({ status: 2, stdout: '', stderr: 'no' });
    const unexpected = () => {
      throw new Error('the engine must not start');
    };
    writeFileSync(path.join(plan.reportDir, ENGINE_SARIF), 'stale');

    expect(pmdRulesetsWithEngine(plan, { NITPICKER_ENGINE: 'off' }, { run: unexpected })).toEqual(
      plan.rulesets,
    );
    expect(existsSync(path.join(plan.reportDir, ENGINE_SARIF))).toBe(false);
    expect(
      pmdRulesetsWithEngine(plan, environment, { run: failing, loadCheck: loadsFine }),
    ).toEqual(plan.rulesets);
    expect(
      pmdRulesetsWithEngine({ ...plan, javaHome: plan.reportDir }, environment, {
        run: unexpected,
        loadCheck: loadsFine,
      }),
    ).toEqual(plan.rulesets);
    expect(existsSync(path.join(plan.reportDir, ENGINE_SARIF))).toBe(false);
  });

  it('leaves every rule to PMD when the engine ends well without a report it can read', () => {
    const { plan, environment } = setup();
    const silent = () => ({ status: 0, stdout: '', stderr: '' });
    const garbled = () => {
      writeFileSync(path.join(plan.reportDir, 'pmd-engine-report.json'), '{"findings": [');
      return silent();
    };
    writeFileSync(path.join(plan.reportDir, 'pmd-engine-report.json'), '{"findings": []}');

    expect(pmdRulesetsWithEngine(plan, environment, { run: silent, loadCheck: loadsFine })).toEqual(
      plan.rulesets,
    );
    expect(
      pmdRulesetsWithEngine(plan, environment, { run: garbled, loadCheck: loadsFine }),
    ).toEqual(plan.rulesets);
    expect(existsSync(path.join(plan.reportDir, ENGINE_SARIF))).toBe(false);
  });
});

function wholeEngineSetup(extra: string): Setup {
  const { plan, environment } = setup();
  const root = path.dirname(plan.reportDir);
  const main = path.join(root, 'all.xml');
  writeFileSync(
    main,
    `${HEAD}<rule name="Fast" language="java" class="${XPATH}" message="Fast">` +
      `<properties><property name="xpath"><value>//A</value></property></properties></rule>` +
      `${extra}</ruleset>`,
  );
  return { plan: { ...plan, rulesets: [main], project: [] }, environment };
}

describe('pmdRulesetsWithEngine when no rule is left on PMD', () => {
  it('runs no PMD and keeps the engine findings', () => {
    const { plan, environment } = wholeEngineSetup(UNUSED_SUPPRESSION_RULE);
    const file = path.join(path.dirname(plan.reportDir), 'src/main/A.java');
    const started: Started[] = [];

    const rulesets = pmdRulesetsWithEngine(plan, environment, {
      run: engineWriting(
        {
          findings: [{ file, rule: 'Fast', line: 2, column: 1, message: 'Fast' }],
          syntaxErrorFiles: [],
        },
        started,
      ),
    });

    expect(rulesets).toEqual([]);
    expect(started).toHaveLength(1);
    expect(parseJson(readFileSync(path.join(plan.reportDir, ENGINE_SARIF), 'utf8'))).toEqual({
      version: '2.1.0',
      runs: [
        {
          tool: { driver: { name: 'PMD', rules: [] } },
          results: [
            {
              ruleId: 'Fast',
              message: { text: 'Fast' },
              level: 'note',
              locations: [
                {
                  physicalLocation: {
                    artifactLocation: { uri: `file://${file}` },
                    region: { startLine: 2, startColumn: 1 },
                  },
                },
              ],
            },
          ],
        },
      ],
    });
  });

  it('leaves every rule to PMD when unused suppressions need rules that PMD runs', () => {
    const { plan, environment } = wholeEngineSetup(
      `${UNUSED_SUPPRESSION_RULE}<rule name="Coded" language="java" class="demo.Coded" message="coded"/>`,
    );
    const unexpected = () => {
      throw new Error('the engine must not start');
    };

    expect(pmdRulesetsWithEngine(plan, environment, { run: unexpected })).toEqual(plan.rulesets);
    expect(existsSync(path.join(plan.reportDir, ENGINE_SARIF))).toBe(false);
  });

  it.each([
    ['contains unused suppressions', UNUSED_SUPPRESSION_RULE],
    ['cannot be read', '<rule ref="custom/rules.xml"/>'],
  ])('leaves every rule to PMD when the project ruleset %s', (_case, rule) => {
    const { plan, environment } = setup();
    const [project = ''] = plan.project;
    writeFileSync(project, `${HEAD}${rule}</ruleset>`);
    const started: Started[] = [];
    const run = engineWriting({ findings: [], syntaxErrorFiles: [] }, started);

    expect(pmdRulesetsWithEngine(plan, environment, { run, loadCheck: loadsFine })).toEqual(
      plan.rulesets,
    );
    expect(started).toHaveLength(0);
    expect(existsSync(path.join(plan.reportDir, ENGINE_SARIF))).toBe(false);
  });
});

describe('pmdRulesetsWithEngine with rulesets the project touches', () => {
  it('leaves a ruleset of nitpicker that cannot be split whole with PMD and still answers the rest', () => {
    const { plan, environment } = setup();
    const [, , tests = ''] = plan.rulesets;
    writeFileSync(tests, `${HEAD}<rule ref="custom/rules.xml"/></ruleset>`);
    const { lines, log } = logged();

    const rulesets = pmdRulesetsWithEngine(plan, environment, {
      run: engineWriting(NO_FINDINGS),
      loadCheck: loadsFine,
      log,
    });

    expect(rulesets).toEqual([path.join(plan.reportDir, 'pmd-0-coded.xml'), tests]);
    expect(lines).toEqual([]);
  });

  it('vouches a rule the project overlays in a ruleset that is not its own, and checks that ruleset', () => {
    const { plan, environment } = setup();
    const [main = '', , tests = ''] = plan.rulesets;
    const loading = loadChecking({ status: 0, stderr: '' });

    const rulesets = pmdRulesetsWithEngine(
      { ...plan, project: [], overlaid: ['FastTest'], rulesets: [main, tests] },
      environment,
      {
        run: engineWriting(NO_FINDINGS),
        loadCheck: loading.check,
      },
    );

    expect(rulesets).toEqual([path.join(plan.reportDir, 'pmd-0-coded.xml')]);
    expect(loading.calls.map(({ argumentList }) => argumentList.at(-3))).toEqual([tests]);
    expect(
      parseJson(readFileSync(path.join(plan.reportDir, 'pmd-engine-rules.json'), 'utf8')),
    ).toEqual([
      { ...xpathRule('Fast'), exclude: [`${path.dirname(plan.reportDir)}/src/test/.*`] },
      {
        ...xpathRule('FastTest'),
        exclude: [`${path.dirname(plan.reportDir)}/src/main/.*`],
        vouch: true,
      },
      ...contextMarkRules(),
    ]);
  });

  it('does not load the rulesets in PMD when no rule of the project is on the engine', () => {
    const { plan, environment } = setup();
    const loading = loadChecking({ status: 1, stderr: 'unexpected' });

    const rulesets = pmdRulesetsWithEngine({ ...plan, project: [] }, environment, {
      run: engineWriting(NO_FINDINGS),
      loadCheck: loading.check,
    });

    expect(rulesets).toEqual([path.join(plan.reportDir, 'pmd-0-coded.xml')]);
    expect(loading.calls).toEqual([]);
  });

  it('loads the rulesets with the JDK of the build when no load check is given', () => {
    const { plan, environment } = engineProjectSetup(projectWith, queryRule('Theirs'));
    const [, project = ''] = plan.rulesets;
    const java = path.join(plan.javaHome, 'bin', 'java');
    const record = path.join(plan.reportDir, 'java-arguments.txt');
    projectWith({});
    const script = (exit: number) =>
      `#!/bin/sh\nprintf '%s\\n' "$@" > '${record}'\necho '[main] ERROR net.sourceforge.pmd.cli - Cannot load ruleset' >&2\nexit ${String(exit)}\n`;
    const { lines, log } = logged();
    mkdirSync(path.dirname(java), { recursive: true });
    writeFileSync(java, script(1));
    chmodSync(java, 0o755);

    const rulesets = pmdRulesetsWithEngine(plan, environment, {
      run: engineWriting(NO_FINDINGS),
      log,
    });

    expect(rulesets).toEqual(plan.rulesets);
    expect(readFileSync(record, 'utf8').split('\n')).toEqual([
      ...['-cp', '/pmd-cli.jar:/pmd-java.jar', 'net.sourceforge.pmd.cli.PmdCli', 'check'],
      ...['--no-cache', '--no-progress', '--format', 'text'],
      ...['--report-file', path.join(plan.reportDir, 'pmd-load-check.txt')],
      ...['--rulesets', project],
      ...['--file-list', path.join(plan.reportDir, 'pmd-load-check-files.txt'), ''],
    ]);
    expect(lines).toEqual([
      `${FALLBACK}PMD does not load ${project}: [main] ERROR net.sourceforge.pmd.cli - Cannot load ruleset\n`,
    ]);

    writeFileSync(java, script(0));

    expect(pmdRulesetsWithEngine(plan, environment, { run: engineWriting(NO_FINDINGS) })).toEqual(
      [],
    );
  });
});

describe('enginePlanOf', () => {
  it('reads the plan the build wrote and appends the guard rulesets', () => {
    expect(enginePlanOf(undefined, '/report', [])).toBeUndefined();
    expect(
      enginePlanOf(
        {
          rulesets: ['/a.xml'],
          project: ['/project.xml'],
          overlaid: ['Mine'],
          pmdClasspath: ['/pmd-cli.jar'],
          sources: ['/src'],
          auxClasspath: '/aux.txt',
          pmdJar: '/pmd-java.jar',
          javaHome: '/jdk',
          suppressMarker: 'X',
          mainSources: ['/src/main'],
        },
        '/report',
        ['/guards.xml'],
      ),
    ).toEqual({
      reportDir: '/report',
      rulesets: ['/a.xml', '/guards.xml'],
      project: ['/project.xml'],
      overlaid: ['Mine'],
      pmdClasspath: ['/pmd-cli.jar'],
      sources: ['/src'],
      auxClasspath: '/aux.txt',
      pmdJar: '/pmd-java.jar',
      javaHome: '/jdk',
      suppressMarker: 'X',
      mainSources: ['/src/main'],
    });
  });
});
