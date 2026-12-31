import { writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../core/diff/git/test-support/fixture-files.mts';
import { readConfigFile } from '../../../core/configuration/config.mts';
import { createJavaAnalyzer } from './java-analyzer.mts';
import { JAVA_TOOLS } from '../catalog/gradle-presets.mts';
import { lintBaselineProperties } from './collect/gradle-run/gradle-arguments.mts';
import { parseJavaRunnerArguments, JAVA_CONFIGURATION } from './java-policy.mts';
import { validateJavaConfig } from '../catalog/java-config.mts';
import { configureRunnerAnalyzer } from '../../../core/tooling/runner-language/configure/configure-runner.mts';
import type { RunnerAnalyzer } from '../../../core/tooling/runner-language/configure/configure-types.mts';
import type { JavaConfigureOptions } from './typed/java-policy-types.mts';

const { temporaryRoot } = useGitFixtures();

const configureJava = (analyzer: RunnerAnalyzer, options: JavaConfigureOptions) =>
  configureRunnerAnalyzer(analyzer, options, JAVA_CONFIGURATION);

function hashFor(configured: RunnerAnalyzer, root: string): unknown {
  const resolve = configured.resolveConfigurationHash;
  if (resolve === undefined) {
    throw new Error('The analyzer has no resolveConfigurationHash');
  }
  return resolve(root);
}

const context = () => ({
  projectRoot: '/p',
  toolRoot: '/t',
  snapshot: 'head',
  projectPolicyRoot: tmpdir(),
  baselineRoot: tmpdir(),
});

describe('the Java configuration of an analyzer', () => {
  it('leaves the analyzer untouched without any shared config', () => {
    const analyzer = createJavaAnalyzer();
    expect(configureJava(analyzer, {})).toBe(analyzer);
  });

  it('hands thresholds, exclude, inventory and roots to the runner and changes the hash', () => {
    const analyzer = createJavaAnalyzer();
    const configured = configureJava(analyzer, {
      thresholds: { crapLimit: 12 },
      exclude: ['a/**', 'b/*.java'],
      legacyInventory: 'legacy.json',
    });

    const { args, semiSpaceMegabytes } = configured.createInvocation(context());
    expect(semiSpaceMegabytes).toBe(16);
    const parsed = parseJavaRunnerArguments(args.slice(1));

    expect(parsed['projectRoot']).toBe('/p');
    expect(parsed.policy).toEqual({
      crapLimit: 12,
      fileLimits: undefined,
      exclude: ['a/**', 'b/*.java'],
      exceptions: [],
      legacyInventory: 'legacy.json',
      policyRoot: '/tmp',
      baselineRoot: '/tmp',
      snapshot: 'head',
      preset: undefined,
      kotlinFormatter: undefined,
      kotlinDetektConfig: undefined,
    });
    expect(configured.configurationHash).not.toBe(analyzer.configurationHash);
    expect(configureJava(analyzer, { thresholds: { crapLimit: 13 } }).configurationHash).not.toBe(
      configured.configurationHash,
    );
    expect(configured['legacyInventory']).toBe('legacy.json');
  });

  it('hands the size thresholds to the runner', () => {
    const analyzer = createJavaAnalyzer();
    const policyOf = (options: JavaConfigureOptions) =>
      parseJavaRunnerArguments(
        configureJava(analyzer, options).createInvocation(context()).args.slice(1),
      ).policy;

    expect(
      policyOf({
        thresholds: { classMethods: 25, classFields: 12, inheritanceDepth: 4, folderDepth: 5 },
      }).fileLimits,
    ).toEqual({ classMethods: 25, classFields: 12, inheritanceDepth: 4, folderDepth: 5 });
  });

  it('hands each exception to the runner with its rule, paths and function and changes the hash', () => {
    const analyzer = createJavaAnalyzer({ kotlin: true });
    const exceptions = [
      {
        rule: 'detekt.style.ForbiddenMethodCall',
        paths: ['a/Main.kt', 'b/**'],
        reason: 'Entry point.',
      },
      { rule: 'detekt.style.UseDataClass', paths: ['c/*.kt'], reason: 'Mapped by a framework.' },
      {
        rule: 'changed-branch-coverage',
        paths: ['d/Store.kt'],
        function: 'Store.save',
        reason: 'Defensive branch.',
      },
    ];
    const configured = configureJava(analyzer, { exceptions });

    const parsed = parseJavaRunnerArguments(configured.createInvocation(context()).args.slice(1));

    expect(parsed.policy.exceptions).toEqual([
      { rule: 'detekt.style.ForbiddenMethodCall', paths: ['a/Main.kt', 'b/**'] },
      { rule: 'detekt.style.UseDataClass', paths: ['c/*.kt'] },
      { rule: 'changed-branch-coverage', paths: ['d/Store.kt'], function: 'Store.save' },
    ]);
    expect(configured.configurationHash).not.toBe(analyzer.configurationHash);
    expect(
      configureJava(analyzer, { exceptions: exceptions.slice(0, 1) }).configurationHash,
    ).not.toBe(configured.configurationHash);
  });

  it('hands the Kotlin formatter and detekt config to the runner and changes the hash', () => {
    const analyzer = createJavaAnalyzer({ kotlin: true });
    const configured = configureJava(analyzer, {
      kotlin: { formatter: 'ktfmt', detektConfig: 'tools/rules.yml' },
    });

    const parsed = parseJavaRunnerArguments(configured.createInvocation(context()).args.slice(1));

    expect(parsed.policy).toEqual({
      crapLimit: undefined,
      exclude: [],
      exceptions: [],
      legacyInventory: undefined,
      policyRoot: '/tmp',
      baselineRoot: '/tmp',
      snapshot: 'head',
      preset: 'kotlin',
      kotlinFormatter: 'ktfmt',
      kotlinDetektConfig: 'tools/rules.yml',
    });
    expect(configured.configurationHash).not.toBe(analyzer.configurationHash);
    expect(
      configureJava(analyzer, { kotlin: { detektConfig: 'tools/rules.yml' } }).configurationHash,
    ).not.toBe(analyzer.configurationHash);
  });

  it('declares every tool the Java reports produce', () => {
    const expected = [...JAVA_TOOLS, 'facts', 'build', 'tests', 'custom-rules', 'maven', 'gradle'];
    expect(createJavaAnalyzer().reportedTools).toEqual(expected);
    expect([...new Set(JAVA_TOOLS)].sort()).toEqual([
      'archunit',
      'checkstyle',
      'coupling',
      'crap',
      'dependencies',
      'duplicates',
      'effects',
      'errorprone',
      'forbiddenapis',
      'google-java-format',
      'jacoco',
      'javac',
      'palantir-java-format',
      'pit',
      'pmd',
      'spotbugs',
      'spring',
      'structure',
      'test-runtime',
    ]);
  });
});

describe('the duplicate folder list', () => {
  it('reaches the runner, also when it is empty, and changes the hash', () => {
    const analyzer = createJavaAnalyzer();
    const listed = configureJava(analyzer, { duplicates: { skippedFolders: ['target'] } });
    const empty = configureJava(analyzer, { duplicates: { skippedFolders: [] } });
    const policyOf = (configured: RunnerAnalyzer) =>
      parseJavaRunnerArguments(configured.createInvocation(context()).args.slice(1)).policy;

    expect(policyOf(listed).duplicateSkippedFolders).toEqual(['target']);
    expect(policyOf(empty).duplicateSkippedFolders).toEqual([]);
    expect(new Set([analyzer, listed, empty].map((entry) => entry.configurationHash)).size).toBe(3);
    expect(configureJava(analyzer, { duplicates: {} })).toBe(analyzer);
  });

  it('is left unset without the option', () => {
    expect(
      parseJavaRunnerArguments(['--project-root', '/p']).policy.duplicateSkippedFolders,
    ).toBeUndefined();
  });

  it.each(['"build"', '[1]', '{}'])('rejects %s when it is not a list of names', (value) => {
    expect(() =>
      parseJavaRunnerArguments(['--project-root', '/p', '--duplicate-skipped-folders', value]),
    ).toThrow('--duplicate-skipped-folders must be a JSON array of folder names');
  });
});

describe('the baseline moves file', () => {
  function movesFile() {
    const root = temporaryRoot('java-moves-');
    writeFileSync(path.join(root, 'moves.json'), '[]');
    return path.join(root, 'moves.json');
  }

  it('hands the renames of a change to the runner when the head run has them', () => {
    const configured = configureJava(createJavaAnalyzer(), { exclude: ['a/**'] });
    const baselineMovesFile = movesFile();
    const { args } = configured.createInvocation({ ...context(), baselineMovesFile });
    const { policy } = parseJavaRunnerArguments(args.slice(1));

    expect([policy.exclude, policy.baselineMovesFile]).toEqual([['a/**'], baselineMovesFile]);
    expect(
      parseJavaRunnerArguments(configured.createInvocation(context()).args.slice(1)).policy,
    ).not.toHaveProperty('baselineMovesFile');
  });

  it.each([[[]], [['/missing/moves.json']], [[tmpdir()]]])(
    'rejects the option without an existing file (%j)',
    (rest) => {
      expect(() =>
        parseJavaRunnerArguments(['--project-root', '/p', '--baseline-moves-file', ...rest]),
      ).toThrow('--baseline-moves-file must be a file');
    },
  );
});

describe('project tool configs', () => {
  function projectWith(files: Readonly<Record<string, string>>): string {
    const root = temporaryRoot('nitpicker-java-tools-');
    writeFiles(root, files);
    return root;
  }
  const tools = {
    pmd: { precedence: ['project', 'nitpicker'] },
    checkstyle: { precedence: ['project'] },
  };

  it('hands the precedence to the runner and hashes the project files it opts into', () => {
    const analyzer = createJavaAnalyzer();
    const configured = configureJava(analyzer, { tools });
    const root = projectWith({ 'config/pmd/ruleset.xml': '<ruleset/>' });

    const parsed = parseJavaRunnerArguments(configured.createInvocation(context()).args.slice(1));
    const before = hashFor(configured, root);
    writeFileSync(path.join(root, 'config/pmd/ruleset.xml'), '<ruleset name="edited"/>');

    expect(parsed.policy['toolPrecedence']).toEqual({
      pmd: ['project', 'nitpicker'],
      checkstyle: ['project'],
    });
    expect(configured.configurationHash).not.toBe(analyzer.configurationHash);
    expect(hashFor(configured, root)).not.toBe(before);
    expect(configureJava(analyzer, {}).resolveConfigurationHash).toBeUndefined();
  });

  it('hashes every file in the opted-in config folders', () => {
    const configured = configureJava(createJavaAnalyzer(), { tools });
    const root = projectWith({
      'config/pmd/ruleset.xml': '<ruleset/>',
      'config/checkstyle/checkstyle.xml': '<module/>',
      'config/checkstyle/suppressions.xml': '<suppressions/>',
    });

    const before = hashFor(configured, root);
    writeFileSync(
      path.join(root, 'config/checkstyle/suppressions.xml'),
      '<suppressions> </suppressions>',
    );

    expect(hashFor(configured, root)).not.toBe(before);
  });

  it('hands a build-declared tool to the runner and hashes only the settings it reads', () => {
    const spotbugs = { spotbugs: { precedence: ['project'] } };
    const configured = configureJava(createJavaAnalyzer(), { tools: spotbugs });
    const root = projectWith({
      'build.gradle': "spotbugs { effort = 'max' }\n",
      'settings.gradle': '',
    });

    const parsed = parseJavaRunnerArguments(configured.createInvocation(context()).args.slice(1));
    const before = hashFor(configured, root);
    writeFileSync(
      path.join(root, 'build.gradle'),
      "dependencies { }\nspotbugs { effort = 'max' }\n",
    );
    const unchanged = hashFor(configured, root);
    writeFileSync(path.join(root, 'build.gradle'), "spotbugs { effort = 'more' }\n");

    expect(parsed.policy['toolPrecedence']).toEqual({ spotbugs: ['project'] });
    expect(unchanged).toBe(before);
    expect(hashFor(configured, root)).not.toBe(before);
  });

  it('chains the project files into the legacy inventory hash', () => {
    const configured = configureJava(createJavaAnalyzer(), {
      tools,
      legacyInventory: 'nitpicker.legacy.json',
    });
    const root = projectWith({ 'config/pmd/ruleset.xml': '<ruleset/>' });

    const before = hashFor(configured, root);
    writeFileSync(path.join(root, 'config/pmd/ruleset.xml'), '<ruleset name="edited"/>');

    expect(hashFor(configured, root)).not.toBe(before);
  });
});

describe('lintBaselineProperties', () => {
  it('passes the base project root to the head run only', () => {
    expect(lintBaselineProperties({ snapshot: 'head', baselineRoot: '/base/app' })).toEqual([
      '-Pnitpicker.lintBaseline=/base/app',
    ]);
    expect(lintBaselineProperties({ snapshot: 'base', baselineRoot: '/base/app' })).toEqual([]);
    expect(lintBaselineProperties({ snapshot: 'head' })).toEqual([]);
    expect(lintBaselineProperties()).toEqual([]);
  });
});

describe('Java file limits', () => {
  it('hands file-limit thresholds and their exceptions to the runner', () => {
    const configured = configureJava(createJavaAnalyzer(), {
      thresholds: { crapLimit: 12, fileLines: 400, folderFiles: 12 },
      exceptions: [{ rule: 'folder-files-limit', paths: ['src/main/java/icons/**'], reason: 'x' }],
    });

    const parsed = parseJavaRunnerArguments(configured.createInvocation(context()).args.slice(1));

    expect(parsed.policy.fileLimits).toEqual({ fileLines: 400, folderFiles: 12 });
    expect(parsed.policy.exceptions).toEqual([
      { rule: 'folder-files-limit', paths: ['src/main/java/icons/**'] },
    ]);
  });

  it('passes no file limits when the config sets none', () => {
    const configured = configureJava(createJavaAnalyzer(), {
      thresholds: { crapLimit: 12 },
    });
    const parsed = parseJavaRunnerArguments(configured.createInvocation(context()).args.slice(1));
    expect(parsed.policy.fileLimits).toBeUndefined();
  });

  it('hands the test time budgets to the runner', () => {
    const configured = configureJava(createJavaAnalyzer(), {
      thresholds: { unitTestSeconds: 2, integrationTestSeconds: 40 },
    });

    const parsed = parseJavaRunnerArguments(configured.createInvocation(context()).args.slice(1));

    expect(parsed.policy.testSeconds).toEqual({ unitTestSeconds: 2, integrationTestSeconds: 40 });
    expect(parsed.policy.fileLimits).toBeUndefined();
  });

  it('rejects file limits that are not a JSON object', () => {
    expect(() => parseJavaRunnerArguments(['--project-root', '/p', '--file-limits', '[]'])).toThrow(
      '--file-limits must be a JSON object',
    );
  });
});

const JAVA_USAGE = new Error(
  'Usage: java-runner.mjs --project-root <directory> [--snapshot base|head] [--policy-root <directory>] [--baseline-root <directory>] [--log-root <directory> --log-label <path>] [--crap-limit <number>] [--exclude <glob>]... [--exception <json>]... [--legacy-inventory <path>] [--kotlin-detekt-config <path>] [--file-limits <json>] [--test-seconds <json>] [--test-console-allow <json array>] [--duplicate-skipped-folders <json array>] [--mutation-scope <json array>] [--preset java|kotlin] [--kotlin-formatter ktlint|ktfmt|none] [--build-tool maven|gradle] [--<tool>-precedence <layers>]...',
);

describe('parseJavaRunnerArguments', () => {
  it('rejects unknown options, missing values and a bad CRAP limit', () => {
    expect(() => parseJavaRunnerArguments(['--project-root'])).toThrow(JAVA_USAGE);
    expect(() => parseJavaRunnerArguments(['--project-root', '/p', '--nope', 'x'])).toThrow(
      JAVA_USAGE,
    );
    expect(() => parseJavaRunnerArguments(['--snapshot', 'head'])).toThrow(JAVA_USAGE);
    expect(() => parseJavaRunnerArguments(['--project-root', '/p', '--crap-limit', '0'])).toThrow(
      /positive number/,
    );
  });

  it('passes the generated-sources opt-in to the runner', () => {
    const args = ['--project-root', '/p'];
    const opted = parseJavaRunnerArguments([...args, '--analyze-generated-sources', 'true']);

    const plain = parseJavaRunnerArguments(args).policy;

    expect(plain).not.toHaveProperty('analyzeGeneratedSources');
    expect(opted.policy).toEqual({ ...plain, analyzeGeneratedSources: true });
  });

  it('leaves the preset to the caller and accepts the kotlin preset with a formatter', () => {
    expect(parseJavaRunnerArguments(['--project-root', '/p']).policy).toEqual({
      crapLimit: undefined,
      exclude: [],
      exceptions: [],
      legacyInventory: undefined,
      policyRoot: undefined,
      baselineRoot: undefined,
      snapshot: 'head',
      preset: undefined,
      kotlinFormatter: undefined,
      kotlinDetektConfig: undefined,
    });
    expect(
      parseJavaRunnerArguments([
        '--project-root',
        '/p',
        '--preset',
        'kotlin',
        '--kotlin-formatter',
        'none',
        '--kotlin-detekt-config',
        'detekt.yaml',
      ]).policy,
    ).toEqual({
      crapLimit: undefined,
      exclude: [],
      exceptions: [],
      legacyInventory: undefined,
      policyRoot: undefined,
      baselineRoot: undefined,
      snapshot: 'head',
      preset: 'kotlin',
      kotlinFormatter: 'none',
      kotlinDetektConfig: 'detekt.yaml',
    });
  });

  it.each([
    'nojson',
    '{"paths":["a"]}',
    '{"rule":"r"}',
    '{"rule":"r","paths":[1]}',
    '{"rule":"r","paths":["a"],"function":3}',
  ])('rejects the exception %s without a rule, paths and a text function', (value) => {
    expect(() => parseJavaRunnerArguments(['--project-root', '/p', '--exception', value])).toThrow(
      JAVA_USAGE,
    );
  });

  it('keeps a colon inside a glob and a function', () => {
    const entry = { rule: 'r', paths: ['a:b/**'], function: 'Calc::run' };

    expect(
      parseJavaRunnerArguments(['--project-root', '/p', '--exception', JSON.stringify(entry)])
        .policy.exceptions,
    ).toEqual([entry]);
  });

  it('rejects an unknown preset or Kotlin formatter', () => {
    expect(() => parseJavaRunnerArguments(['--project-root', '/p', '--preset', 'scala'])).toThrow(
      '--preset must be one of: java, kotlin',
    );
    expect(() =>
      parseJavaRunnerArguments(['--project-root', '/p', '--kotlin-formatter', 'prettier']),
    ).toThrow('--kotlin-formatter must be one of: ktlint, ktfmt, none');
  });
});

describe('validateJavaConfig', () => {
  it('asks for the printed name of a Checkstyle check instead of its class', () => {
    const exception = { rule: 'checkstyle/Indentation', paths: ['src/**'], reason: 'Legacy' };
    const byClass = {
      ...exception,
      rule: 'checkstyle/com.puppycrawl.tools.checkstyle.checks.indentation.IndentationCheck',
    };

    expect(() => {
      validateJavaConfig({ preset: 'java', exceptions: [exception] });
    }).not.toThrow();
    expect(() => {
      validateJavaConfig({ preset: 'java', exceptions: [byClass] });
    }).toThrow(
      `"exceptions[0].rule" names a Checkstyle check by class; findings print the check's name, so write "checkstyle/Indentation"`,
    );
  });
});

describe('the no-production-runtime exception in nitpicker.config.json', () => {
  function configOf(preset: string, rule: string) {
    const root = temporaryRoot('nitpicker-config-');
    const exception = { rule, paths: ['src/test/**'], reason: 'checks the schema only' };
    writeFileSync(
      path.join(root, 'nitpicker.config.json'),
      JSON.stringify({ preset, exceptions: [exception] }),
    );
    return readConfigFile(root);
  }

  it.each([
    ['java', 'no-production-runtime'],
    ['java', 'test-runtime/no-production-runtime'],
    ['kotlin', 'no-production-runtime'],
    ['kotlin', 'test-runtime/no-production-runtime'],
  ])('is accepted by config validation for the %s preset as %s', (preset, rule) => {
    expect(configOf(preset, rule).exceptions).toEqual([
      { rule: 'no-production-runtime', paths: ['src/test/**'], reason: 'checks the schema only' },
    ]);
  });
});
