import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { spawnSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { GRADLE_DIRECTORY } from '../../catalog/java-build.mts';
import {
  nitpickerCheckstyleConfig,
  reportingCheckstyleConfig,
  withGuardChecks,
} from '../checkstyle/checkstyle-config.mts';
import { layerCheckstyle } from '../../adapters/tool-config/checkstyle/checkstyle-layers.mts';
import { unformattedCheckstyle } from '../../adapters/tool-config/checkstyle/unformatted-checks.mts';
import { scopedRuleset } from '../rulesets/pmd-rulesets.mts';
import {
  ON_ENGINE,
  SPOTBUGS_ENGINE_ARGUMENTS,
  SPOTBUGS_ENGINE_SARIF,
  SPOTBUGS_HAND_BACK_ARGUMENTS,
} from '../spotbugs/spotbugs-engine.mts';
import {
  spotbugsArgumentsFor,
  spotbugsDroppedArguments,
} from '../spotbugs/detectors/spotbugs-detectors.mts';
import { STRUCTURE_ENGINE_LOG } from '../structure/structure-engine.mts';
import { PMD_RULESETS_LIST, PMD_RUN_RULESETS_LIST } from '../rulesets/pmd-guards.mts';
import { SPOTBUGS_NOTICE } from '../test-support/engine-writing.mts';
import { parseJson } from '../../../../shared/values/readers.mts';
import { main, writeRules } from './write-rules.mts';

const roots: string[] = [];
const BUNDLED_CHECKS = [
  '<module name="Checker"><module name="TreeWalker">',
  '<module name="IllegalTokenText"><property name="format" value="x"/></module>',
  '<module name="GoogleNonConstantFieldName"/><module name="MethodName">',
  '<property name="format" value="^[a-z]$"/></module><module name="TodoComment">',
  '<property name="id" value="TodoFormat"/></module></module></module>',
].join('');

afterEach(() => {
  vi.unstubAllEnvs();
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('write-rules', () => {
  it('writes the PMD guard rulesets of a plan file and lists them for the init script', () => {
    const reportDir = mkdtempSync(path.join(tmpdir(), 'nitpicker-write-rules-'));
    roots.push(reportDir);
    const plan = path.join(reportDir, 'pmd-plan.json');
    writeFileSync(
      plan,
      JSON.stringify({
        reportDir,
        testDirectories: [],
        compiler: { release: null, source: '11', target: '11', encoding: null, args: [] },
      }),
    );

    main(['pmd-guards', plan]);

    expect(readFileSync(path.join(reportDir, PMD_RULESETS_LIST), 'utf8').split(',')).toEqual([
      path.join(reportDir, 'pmd-guards-main.xml'),
    ]);
    expect(readFileSync(path.join(reportDir, 'pmd-guards-main.xml'), 'utf8')).toBe(
      scopedRuleset(
        'nitpicker-guards-main',
        path.join(GRADLE_DIRECTORY, 'rules/guards-ruleset.xml'),
        {
          directories: [],
          skipped: ['InstanceofThenCast', 'CollectorsToList'],
        },
      ),
    );
  });

  it('lists the rulesets PMD still runs when the plan hands rules to the engine', () => {
    vi.stubEnv('NITPICKER_ENGINE', 'off');
    vi.stubEnv('NITPICKER_JAVA_CUSTOM_RULES', '');
    const reportDir = mkdtempSync(path.join(tmpdir(), 'nitpicker-write-rules-'));
    roots.push(reportDir);
    const plan = path.join(reportDir, 'pmd-plan.json');
    writeFileSync(
      plan,
      JSON.stringify({
        reportDir,
        testDirectories: [],
        compiler: { release: null, source: '11', target: '11', encoding: null, args: [] },
        engine: { rulesets: ['/project/pmd.xml'], sources: ['/project/src/main/java'] },
      }),
    );

    main(['pmd-guards', plan]);

    expect(readFileSync(path.join(reportDir, PMD_RUN_RULESETS_LIST), 'utf8').split(',')).toEqual([
      '/project/pmd.xml',
      path.join(reportDir, 'pmd-safe-pmd-guards-main.xml'),
    ]);
  });

  it('merges the guard checks into the Checkstyle config of a plan file', () => {
    const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-write-rules-'));
    roots.push(directory);
    const source = path.join(directory, 'source.xml');
    const output = path.join(directory, 'out', 'checkstyle.xml');
    mkdirSync(path.dirname(output));
    writeFileSync(source, '<module name="Checker"><module name="TreeWalker"></module></module>');
    const plan = path.join(directory, 'plan.json');
    writeFileSync(plan, JSON.stringify({ source, output, files: ['checkstyle-all.xml'] }));

    main(['checkstyle-guards', plan]);

    expect(readFileSync(output, 'utf8')).toBe(
      withGuardChecks(readFileSync(source, 'utf8'), ['checkstyle-all.xml']),
    );
  });

  it.each([
    ['none', 'unformatted'],
    ['spring', 'spring'],
    [undefined, 'formatted'],
  ] as const)('writes the Checkstyle config for the java style %s', (javaStyle, formatting) => {
    const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-write-rules-'));
    roots.push(directory);
    const source = path.join(directory, 'source.xml');
    const output = path.join(directory, 'checkstyle.xml');
    writeFileSync(source, BUNDLED_CHECKS);
    const plan = path.join(directory, 'plan.json');
    writeFileSync(plan, JSON.stringify({ source, output, javaStyle, indentation: 2 }));
    const bundled = nitpickerCheckstyleConfig(readFileSync(source, 'utf8'));

    main(['checkstyle-config', plan]);

    expect(readFileSync(output, 'utf8')).toBe(
      reportingCheckstyleConfig(
        formatting === 'unformatted' ? unformattedCheckstyle(bundled, 2) : bundled,
        formatting,
      ),
    );
  });

  it.each([
    [true, 140],
    [false, 100],
  ])('lays the project over the Checkstyle config, project first %s', (projectWins, max) => {
    const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-write-rules-'));
    roots.push(directory);
    const source = path.join(directory, 'source.xml');
    const output = path.join(directory, 'checkstyle.xml');
    const project = path.join(directory, 'project.xml');
    const plan = path.join(directory, 'plan.json');
    const fileLength = (length: number) =>
      `<module name="FileLength"><property name="max" value="${String(length)}"/></module>`;
    const bundled = BUNDLED_CHECKS.replace(/<\/module>$/, `${fileLength(100)}</module>`);
    writeFileSync(source, bundled);
    writeFileSync(project, `<module name="Checker">${fileLength(140)}</module>`);
    writeFileSync(plan, JSON.stringify({ source, output, indentation: 2, project, projectWins }));

    main(['checkstyle-config', plan]);

    expect(readFileSync(output, 'utf8')).toBe(
      layerCheckstyle({
        nitpickerText: reportingCheckstyleConfig(nitpickerCheckstyleConfig(bundled), 'formatted'),
        projectText: readFileSync(project, 'utf8'),
        projectWins,
      }),
    );
    expect(readFileSync(output, 'utf8')).toContain(`name="max" value="${String(max)}"`);
  });

  it('lets the engine write the structure reports of a plan file', () => {
    const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-write-rules-'));
    roots.push(directory);
    const stub = path.join(directory, 'nitpicker-engine');
    writeFileSync(
      stub,
      '#!/bin/sh\nprintf "[]" > "$3"\nprintf \'{"files":{},"classes":[]}\' > "$5"\n',
    );
    chmodSync(stub, 0o755);
    vi.stubEnv('NITPICKER_ENGINE', stub);
    const structure = path.join(directory, 'structure.json');
    const classes = path.join(directory, 'classes.json');
    const plan = path.join(directory, 'plan.json');
    writeFileSync(
      plan,
      JSON.stringify({ structure, classes, projectDir: directory, roots: ['src/main/java'] }),
    );

    main(['structure-engine', plan]);

    expect(readFileSync(structure, 'utf8')).toBe('[]');
    expect(readFileSync(classes, 'utf8')).toBe('{"files":{},"classes":[]}');
    expect(readFileSync(path.join(directory, STRUCTURE_ENGINE_LOG), 'utf8')).toBe(
      'the engine wrote these reports\n',
    );
  });

  it.each([
    [
      { cause: 'kotlin', module: 'app' },
      'in module app, SpotBugs reads the Java classes of a Kotlin module next to the Kotlin ones',
    ],
    [{ cause: 'settings' }, 'the run uses SpotBugs settings of the project'],
    [
      { cause: 'classes', module: 'app' },
      'in module app, SpotBugs reads class folders that compileJava does not write',
    ],
    [
      { cause: 'processors', detail: '-processor', module: 'app' },
      'in module app, the compiler arguments name annotation processors (-processor)',
    ],
    [
      { cause: 'processors', detail: '-processor' },
      'in module lib, the compiler arguments name annotation processors (-processor)',
    ],
  ])('notes why a module is left to SpotBugs for %j', (left, reason) => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-write-rules-'));
    roots.push(root);
    const reportDir = path.join(root, 'lib', 'build', 'nitpicker');
    mkdirSync(reportDir, { recursive: true });
    writeFileSync(path.join(reportDir, SPOTBUGS_ENGINE_SARIF), 'stale');

    writeRules('spotbugs-left', { reportDir, ...left });

    expect(existsSync(path.join(reportDir, SPOTBUGS_ENGINE_SARIF))).toBe(false);
    expect(
      parseJson(readFileSync(path.join(reportDir, 'engine-notice-spotbugs.json'), 'utf8')),
    ).toEqual({ ...SPOTBUGS_NOTICE, reason, failed: false, ranInstead: true });
  });

  it('rejects an unknown cause to leave a module to SpotBugs', () => {
    expect(() => {
      writeRules('spotbugs-left', { reportDir: '/nowhere', cause: 'weather' });
    }).toThrow(new Error('unknown cause to leave a module to SpotBugs: weather'));
  });

  it('rejects an unknown kind', () => {
    expect(() => {
      writeRules('spotbugs', {});
    }).toThrow(new Error('unknown rule configuration kind: spotbugs'));
  });
});

const WRITING_ENGINE =
  '#!/bin/sh\nfor last; do :; done\nprintf \'{"schemaVersion":1,"findings":[],"handBacks":[]}\' > "$last"\n';

const HANDING_BACK_ENGINE =
  '#!/bin/sh\nfor last; do :; done\nprintf \'{"schemaVersion":1,"findings":[],"handBacks":[{"file":"/src/A.java","rules":["*"],"reason":"unparsed"}]}\' > "$last"\n';

function spotbugsEngineRun(
  detectors: string | undefined,
  engine: { script: string } | { off: true } = { script: WRITING_ENGINE },
  inProcess = false,
  jvm = '1',
): {
  readonly stdout: string;
  readonly reportDir: string;
} {
  const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-write-rules-'));
  roots.push(directory);
  const stub = path.join(directory, 'nitpicker-engine');
  writeFileSync(stub, 'script' in engine ? engine.script : '');
  chmodSync(stub, 0o755);
  const reportDir = path.join(directory, 'report');
  mkdirSync(reportDir);
  mkdirSync(path.join(directory, 'jdk', 'jmods'), { recursive: true });
  const source = path.join(directory, 'A.java');
  writeFileSync(source, 'class A {}');
  const plan = path.join(directory, 'plan.json');
  writeFileSync(
    plan,
    JSON.stringify({
      reportDir,
      sources: [source],
      classpath: [],
      classes: [],
      javaHome: path.join(directory, 'jdk'),
    }),
  );
  const engineEnvironment = 'script' in engine ? stub : 'off';
  if (inProcess) {
    vi.stubEnv('NITPICKER_ENGINE', engineEnvironment);
    vi.stubEnv('NITPICKER_SPOTBUGS_DETECTORS', detectors ?? '');
    vi.stubEnv('NITPICKER_SPOTBUGS_JVM', jvm);
    main(['spotbugs-engine', plan]);
    return { stdout: '', reportDir };
  }
  const run = spawnSync(
    process.execPath,
    [path.join(import.meta.dirname, 'write-rules.mts'), 'spotbugs-engine', plan],
    {
      encoding: 'utf8',
      timeout: 30_000,
      env: {
        ...process.env,
        NITPICKER_ENGINE: engineEnvironment,
        NITPICKER_SPOTBUGS_JVM: jvm,
        ...(detectors === undefined ? {} : { NITPICKER_SPOTBUGS_DETECTORS: detectors }),
      },
    },
  );
  expect(run.status).toBe(0);
  return { stdout: run.stdout, reportDir };
}

describe('write-rules spotbugs-engine', () => {
  it('tells the build to start SpotBugs while the engine runs, then writes the engine report', () => {
    const { stdout, reportDir } = spotbugsEngineRun(undefined);

    expect(stdout).toBe('beside\n');
    expect(readFileSync(path.join(reportDir, SPOTBUGS_ENGINE_ARGUMENTS), 'utf8')).toBe(
      spotbugsArgumentsFor(reportDir, ON_ENGINE).join('\n'),
    );
    expect(existsSync(path.join(reportDir, SPOTBUGS_ENGINE_SARIF))).toBe(true);
    expect(existsSync(path.join(reportDir, 'spotbugs.sarif'))).toBe(false);
  });

  it('leaves SpotBugs nothing to run when the engine covers every enabled detector', () => {
    const { stdout, reportDir } = spotbugsEngineRun('ConstructorThrow', undefined, true);

    expect(stdout).toBe('');
    expect(readFileSync(path.join(reportDir, SPOTBUGS_ENGINE_ARGUMENTS), 'utf8')).toBe('');
    expect(existsSync(path.join(reportDir, 'spotbugs.sarif'))).toBe(true);
  });

  it('starts no SpotBugs beside the engine by default, though detectors are left off the engine', () => {
    const { stdout, reportDir } = spotbugsEngineRun(undefined, undefined, false, '');

    expect(stdout).toBe('');
    expect(readFileSync(path.join(reportDir, SPOTBUGS_ENGINE_ARGUMENTS), 'utf8')).toBe('');
    expect(existsSync(path.join(reportDir, SPOTBUGS_ENGINE_SARIF))).toBe(true);
    expect(existsSync(path.join(reportDir, 'spotbugs.sarif'))).toBe(true);
  });

  it('leaves SpotBugs only its own detectors, with an empty engine report, when there is no engine', () => {
    const { stdout, reportDir } = spotbugsEngineRun(undefined, { off: true }, true);

    expect(stdout).toBe('');
    expect(readFileSync(path.join(reportDir, SPOTBUGS_ENGINE_ARGUMENTS), 'utf8')).toBe(
      spotbugsArgumentsFor(reportDir, ON_ENGINE).join('\n'),
    );
    expect(existsSync(path.join(reportDir, SPOTBUGS_ENGINE_SARIF))).toBe(true);
    expect(existsSync(path.join(reportDir, 'engine-notice-spotbugs.json'))).toBe(true);
  });

  it('runs no SpotBugs, with a failure notice, when the engine failed on a set it covers', () => {
    const { stdout, reportDir } = spotbugsEngineRun(
      'ConstructorThrow',
      {
        script: '#!/bin/sh\nexit 3\n',
      },
      true,
    );

    expect(stdout).toBe('');
    expect(readFileSync(path.join(reportDir, SPOTBUGS_ENGINE_ARGUMENTS), 'utf8')).toBe('');
    expect(existsSync(path.join(reportDir, 'spotbugs.sarif'))).toBe(true);
    expect(existsSync(path.join(reportDir, 'engine-notice-spotbugs.json'))).toBe(true);
  });

  it('starts SpotBugs beside the engine in the calling process too', () => {
    const { reportDir } = spotbugsEngineRun(undefined, undefined, true);

    expect(readFileSync(path.join(reportDir, SPOTBUGS_ENGINE_ARGUMENTS), 'utf8')).toBe(
      spotbugsArgumentsFor(reportDir, ON_ENGINE).join('\n'),
    );
    expect(existsSync(path.join(reportDir, SPOTBUGS_ENGINE_SARIF))).toBe(true);
  });

  it('hands the deliberate drops back to SpotBugs when the engine hands a lone module back', () => {
    const { reportDir } = spotbugsEngineRun(
      'ConstructorThrow',
      { script: HANDING_BACK_ENGINE },
      true,
    );

    expect(readFileSync(path.join(reportDir, SPOTBUGS_ENGINE_ARGUMENTS), 'utf8')).toBe(
      spotbugsDroppedArguments(reportDir).join('\n'),
    );
    expect(existsSync(path.join(reportDir, 'spotbugs.sarif'))).toBe(false);
  });

  it('hands the deliberate drops back to SpotBugs when the engine hands a module back beside it', () => {
    const { reportDir } = spotbugsEngineRun(undefined, { script: HANDING_BACK_ENGINE }, true);

    expect(readFileSync(path.join(reportDir, SPOTBUGS_HAND_BACK_ARGUMENTS), 'utf8')).toBe(
      spotbugsDroppedArguments(reportDir).join('\n'),
    );
    expect(existsSync(path.join(reportDir, SPOTBUGS_ENGINE_SARIF))).toBe(false);
  });
});

describe('the write-rules program', () => {
  it('refuses to run without a kind it knows', () => {
    expect(() => {
      writeRules(undefined, {});
    }).toThrow('unknown rule configuration kind: undefined');
  });

  it('refuses to run without a plan file', () => {
    expect(() => {
      main(['pmd-guards']);
    }).toThrow('must hold a rule configuration plan object');
  });

  it('does what its arguments say when started as a program', async () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-write-rules-'));
    roots.push(root);
    const source = path.join(root, 'checkstyle.xml');
    const output = path.join(root, 'out.xml');
    const plan = path.join(root, 'plan.json');
    writeFileSync(source, BUNDLED_CHECKS);
    writeFileSync(plan, JSON.stringify({ source, output, files: [] }));
    const argv = process.argv;
    process.argv = [
      process.execPath,
      path.join(import.meta.dirname, 'write-rules.mts'),
      'checkstyle-guards',
      plan,
    ];
    try {
      vi.resetModules();
      await import('./write-rules.mts');
    } finally {
      process.argv = argv;
    }

    expect(readFileSync(output, 'utf8')).toBe(withGuardChecks(BUNDLED_CHECKS, []));
  });
});
