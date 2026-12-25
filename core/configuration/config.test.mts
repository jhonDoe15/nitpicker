import { describe, expect, it } from 'vitest';
import { describeConfigOverrides } from './config.mts';
import { validateConfig } from './validate.mts';
import { policyHash } from '../diff/reporting/report-model.mts';

const ALL_PRESETS = ['typescript', 'javascript', 'python', 'java', 'kotlin'];

describe('config file', () => {
  it('accepts an empty config and the documented keys', () => {
    expect(validateConfig({})).toEqual({});
    const documented = {
      base: 'origin/develop',
      preset: 'typescript',
      disable: ['knip'],
      thresholds: { crapLimit: 12 },
      exclude: ['generated/**'],
      layout: { sourceRoots: ['lib'], testRoots: ['spec', 'tests'] },
      analyzers: [{ name: 'custom', command: './check.sh', args: ['--json'] }],
    };
    expect(validateConfig(documented)).toEqual(documented);
  });

  it('accepts the java, kotlin and python presets and rejects other presets', () => {
    expect(validateConfig({ preset: 'java' })).toEqual({ preset: 'java' });
    expect(validateConfig({ preset: 'kotlin' })).toEqual({ preset: 'kotlin' });
    expect(validateConfig({ preset: 'python' })).toEqual({ preset: 'python' });
    expect(() => validateConfig({ preset: 'cobol' })).toThrow(
      '"preset" must be one of: typescript, javascript, java, kotlin, python',
    );
  });

  it('accepts python settings only with the python preset', () => {
    const python = { environment: 'uv', formatter: 'black', sourceRoots: ['src'] };
    expect(validateConfig({ preset: 'python', python })).toEqual({ preset: 'python', python });
    expect(() => validateConfig({ preset: 'python', python: { formatter: 'x' } })).toThrow(
      '"python.formatter" must be one of',
    );
    expect(() => validateConfig({ preset: 'java', python })).toThrow(
      '"python" is only supported with "preset": "python"',
    );
    expect(describeConfigOverrides({ preset: 'python', python })).toEqual([
      'preset: "python"',
      `python: ${JSON.stringify(python)}`,
    ]);
  });

  it('lists each python exception separately in the config overrides', () => {
    const exception = { rule: 'T201', paths: ['scripts/**'], reason: 'command line scripts' };

    expect(
      describeConfigOverrides({
        python: { typeChecker: 'mypy', exceptions: [exception, { ...exception, rule: 'B006' }] },
      }),
    ).toEqual([
      'python: {"typeChecker":"mypy"}',
      `exception: ${JSON.stringify(exception)}`,
      `exception: ${JSON.stringify({ ...exception, rule: 'B006' })}`,
    ]);
    expect(describeConfigOverrides({ python: { exceptions: [exception] } })).toEqual([
      `exception: ${JSON.stringify(exception)}`,
    ]);
  });

  it('shares thresholds, exclude, legacyInventory and file-limit exceptions with the python preset', () => {
    const shared = {
      thresholds: { crapLimit: 12 },
      exclude: ['generated/**'],
      legacyInventory: 'config/legacy.json',
    };
    expect(validateConfig({ preset: 'python', ...shared })).toEqual({
      preset: 'python',
      ...shared,
    });
    expect(() => validateConfig({ preset: 'python', layout: { sourceRoots: ['src'] } })).toThrow(
      '"layout.sourceRoots" is not supported with "preset": "python"',
    );
    const exceptions = [{ rule: 'line-length-limit', paths: ['src/urls.py'], reason: 'URL table' }];
    expect(validateConfig({ preset: 'python', exceptions })).toEqual({
      preset: 'python',
      exceptions,
    });
    const functionException = {
      rule: 'crap-score-limit',
      paths: ['src/a.py'],
      function: 'Service.wide',
      reason: 'Legacy',
    };
    expect(
      validateConfig({ preset: 'python', exceptions: [functionException] }).exceptions,
    ).toEqual([functionException]);
    expect(() =>
      validateConfig({
        preset: 'python',
        exceptions: [{ rule: 'nitpicker/no-throw', paths: ['src/**'], reason: 'Legacy' }],
      }),
    ).toThrow('"exceptions" is not supported with "preset": "python"');
    expect(() =>
      validateConfig({
        preset: 'python',
        exceptions: [{ rule: 'T201', paths: ['scripts/**'], reason: 'command line scripts' }],
      }),
    ).toThrow('"exceptions" is not supported with "preset": "python"');
  });

  describe('kotlin options', () => {
    it.each([
      { formatter: 'ktfmt' },
      { formatter: 'none' },
      { detektConfig: 'tools/detekt-rules.yml' },
      {},
    ])('accepts %j with the kotlin preset', (kotlin) => {
      const config = { preset: 'kotlin', kotlin };
      expect(validateConfig(config)).toEqual(config);
    });

    it.each([
      [
        { preset: 'kotlin', kotlin: { formatter: 'prettier' } },
        /must be one of: ktlint, ktfmt, none/,
      ],
      [{ preset: 'kotlin', kotlin: { style: 'google' } }, /unknown key "kotlin.style"/],
      [
        { preset: 'kotlin', kotlin: { detektConfig: '/etc/detekt.yml' } },
        /"kotlin.detektConfig" must be a path inside the project/,
      ],
      [
        { preset: 'kotlin', kotlin: { detektConfig: '../detekt.yml' } },
        /"kotlin.detektConfig" must be a path inside the project/,
      ],
      [
        { preset: 'kotlin', kotlin: { detektConfig: '' } },
        /"kotlin.detektConfig" must be a non-empty string/,
      ],
      [{ preset: 'kotlin', kotlin: 'ktlint' }, /"kotlin" must be an object/],
      [
        { preset: 'java', kotlin: { formatter: 'ktlint' } },
        /only supported with "preset": "kotlin"/,
      ],
      [{ kotlin: { formatter: 'ktlint' } }, /only supported with "preset": "kotlin"/],
    ])('rejects %j', (config, message) => {
      expect(() => validateConfig(config)).toThrow(message);
    });
  });

  it('accepts the javascript preset with the TypeScript-pipeline keys', () => {
    const config = {
      preset: 'javascript',
      layout: { sourceRoots: ['lib'] },
      exceptions: [{ rule: 'nitpicker/no-throw', paths: ['lib/**'], reason: 'A reviewed reason.' }],
      tools: { prettier: { precedence: ['project'] } },
    };
    expect(validateConfig(config)).toEqual(config);
  });

  describe('kotlin exceptions', () => {
    const exception = {
      rule: 'detekt.style.ForbiddenMethodCall',
      paths: ['src/main/kotlin/app/Main.kt'],
      reason: 'The entry point blocks on its coroutine.',
    };

    it('accepts an exception for a one-way rule with the TypeScript shape', () => {
      expect(validateConfig({ preset: 'kotlin', exceptions: [exception] })).toEqual({
        preset: 'kotlin',
        exceptions: [exception],
      });
    });

    it('accepts an exception for a file limit, a slow or an unrun test and leaves line length to detekt', () => {
      const fileLimit = { ...exception, rule: 'folder-files-limit' };
      const lineLength = { ...exception, rule: 'line-length-limit' };
      const slowTest = { ...exception, rule: 'test-runtime/slow-test' };
      const notRun = { ...exception, rule: 'test-runtime/test-not-run' };
      const config = { preset: 'kotlin', thresholds: { unitTestSeconds: 2.5 } };
      const exceptions = [fileLimit, lineLength, slowTest, notRun];
      expect(validateConfig({ ...config, exceptions })).toEqual({ ...config, exceptions });
      expect(() => validateConfig({ preset: 'kotlin', thresholds: { lineLength: 140 } })).toThrow(
        '"kotlin.lineLength" (any number of columns) sets it for ktlint, ktfmt and detekt',
      );
    });

    it('accepts the bare slow-test exception with every preset', () => {
      const slowTest = { ...exception, rule: 'slow-test' };
      expect(
        ALL_PRESETS.map((preset) => validateConfig({ preset, exceptions: [slowTest] })),
      ).toEqual(ALL_PRESETS.map((preset) => ({ preset, exceptions: [slowTest] })));
    });

    it('names the rules that can be lifted when the rule is not one a Kotlin finding prints', () => {
      const other = { ...exception, rule: 'MutableModuleState' };

      expect(() => validateConfig({ preset: 'kotlin', exceptions: [other] })).toThrow(
        /"exceptions\[0\]\.rule" is "MutableModuleState".*detekt\.<ruleset>\.<Rule>.*kotlin-source\/MutableModuleState/,
      );
    });
  });

  it('shares thresholds, exclude and legacyInventory between presets', () => {
    const shared = {
      thresholds: { crapLimit: 12 },
      exclude: ['src/main/java/generated/**'],
      legacyInventory: 'config/legacy.json',
    };
    expect(validateConfig({ preset: 'java', ...shared })).toEqual({ preset: 'java', ...shared });
    expect(validateConfig({ preset: 'typescript', ...shared })).toEqual({
      preset: 'typescript',
      ...shared,
    });
    expect(() => validateConfig({ preset: 'java', thresholds: { crapLimit: 0 } })).toThrow(
      /positive number/,
    );
    const thresholds = { unitTestSeconds: 2, integrationTestSeconds: 20 };
    expect(ALL_PRESETS.map((preset) => validateConfig({ preset, thresholds }))).toEqual(
      ALL_PRESETS.map((preset) => ({ preset, thresholds })),
    );
    expect(() => validateConfig({ preset: 'python', thresholds: { unitTestSeconds: 0 } })).toThrow(
      '"thresholds.unitTestSeconds" must be a positive number',
    );
    expect(() => validateConfig({ preset: 'java', legacyInventory: '../x.json' })).toThrow(
      /inside the project/,
    );
  });

  it('accepts exceptions with the java preset when they name a printed Java rule', () => {
    const exceptions = [
      { rule: 'pmd/SpringConstructorInjection', paths: ['src/main/**'], reason: 'Legacy wiring' },
    ];
    expect(validateConfig({ preset: 'java', exceptions })).toEqual({ preset: 'java', exceptions });
  });

  it.each(['SpringConstructorInjection', 'eslint/no-var', 'pmd/', 'java/gradle-failure'])(
    'rejects the java exception rule %s that is not a printed Java rule',
    (rule) => {
      const exceptions = [{ rule, paths: ['src/main/**'], reason: 'Legacy wiring' }];
      expect(() => validateConfig({ preset: 'java', exceptions })).toThrow(
        '"exceptions[0].rule" must name a finding as it is printed',
      );
    },
  );

  it.each([
    ['java', 'react'],
    ['kotlin', 'react'],
  ])('rejects the %s preset with %s instead of ignoring it', (preset, key) => {
    expect(() => validateConfig({ preset, [key]: {} })).toThrow(
      `"${key}" is not supported with "preset": "${preset}"`,
    );
  });

  it('lets the java preset lift the shared file limits, but not line length or ESLint rules', () => {
    const exceptions = [
      {
        rule: 'folder-files-limit',
        paths: ['src/main/java/icons/**'],
        reason: 'One class per icon',
      },
    ];
    const config = { preset: 'java', thresholds: { fileLines: 400, folderFiles: 12 }, exceptions };
    expect(validateConfig(config)).toEqual(config);
    expect(() =>
      validateConfig({
        preset: 'java',
        exceptions: [{ rule: 'nitpicker/no-throw', paths: ['src/**'], reason: 'Legacy' }],
      }),
    ).toThrow('"exceptions[0].rule" must name a finding as it is printed');
    const longNames = {
      rule: 'line-length-limit',
      paths: ['src/**'],
      reason: 'Long names',
    };
    expect(validateConfig({ preset: 'java', exceptions: [longNames] }).exceptions).toEqual([
      longNames,
    ]);
    expect(() => validateConfig({ preset: 'java', thresholds: { lineLength: 140 } })).toThrow(
      new Error(
        'nitpicker.config.json: "thresholds.lineLength" is not supported with "preset": "java": Java line length follows the formatter (google-java-format wraps at 100, palantir-java-format and Spring Java Format at 120); with the "conventions" key "java.formatter" set to "none", "java.lineLength" (any number of columns) sets it, as does max on LineLength in config/checkstyle/checkstyle.xml once "tools": { "checkstyle": { "precedence": ["project"] } } opts in, and an exception for "line-length-limit" lifts the rule for some paths',
      ),
    );
    expect(() => validateConfig({ preset: 'kotlin', thresholds: { lineLength: 130 } })).toThrow(
      'the Java files follow "java.lineLength" (100 with google-java-format, 120 with palantir-java-format or Spring Java Format, and with no formatter the measured width or 120, or max on LineLength',
    );
  });

  it.each([
    [[], /must be a JSON object/],
    [{ thresholds: { folderFiles: 2.5 } }, /"thresholds.folderFiles" must be a whole number/],
    [{ thresholds: { lineLength: 0 } }, /"thresholds.lineLength" must be a positive number/],
    [{ disable: 'knip' }, /"disable" must be an array/],
    [{ disable: ['a', 'a'] }, /duplicates/],
    [{ thresholds: { crapLimit: 0 } }, /positive number/],
    [{ exclude: [1] }, /"exclude" must be an array/],
    [{ layout: [] }, /"layout" must be an object/],
    [{ layout: { source: ['lib'] } }, /unknown layout key "source"/],
    [{ layout: { sourceRoots: 'lib' } }, /"layout.sourceRoots" must be an array/],
    [{ layout: { sourceRoots: [] } }, /"layout.sourceRoots" must not be empty/],
    [{ layout: { testRoots: ['../spec'] } }, /entries must be directories inside the project/],
    [{ layout: { testRoots: ['.//'] } }, /entries must be directories inside the project/],
    [{ layout: { testRoots: ['./.'] } }, /entries must be directories inside the project/],
    [{ layout: { testRoots: ['.'] } }, /entries must be directories inside the project/],
    [{ layout: { sourceRoots: ['/abs'] } }, /entries must be directories inside the project/],
    [{ layout: { sourceRoots: ['lib/**'] } }, /entries must be directories inside the project/],
    [{ analyzers: [{ name: 'a', command: 'b', extra: 1 }] }, /unknown key "extra"/],
  ])('rejects %j', (config, message) => {
    expect(() => validateConfig(config)).toThrow(message);
  });

  it.each([['.'], ['./'], ['.//']])('accepts %s as a source root', (root) => {
    expect(() => validateConfig({ layout: { sourceRoots: [root] } })).not.toThrow();
  });

  it('accepts "." as a test root when the whole project is a source root too', () => {
    expect(() =>
      validateConfig({ layout: { sourceRoots: ['.'], testRoots: ['.'] } }),
    ).not.toThrow();
  });

  it('accepts the folders the duplicate scan skips, for every preset', () => {
    const duplicates = { skippedFolders: ['dist', 'generated'] };
    expect(ALL_PRESETS.map((preset) => validateConfig({ preset, duplicates }))).toEqual(
      ALL_PRESETS.map((preset) => ({ preset, duplicates })),
    );
    expect(validateConfig({ duplicates: { skippedFolders: [] } })).toEqual({
      duplicates: { skippedFolders: [] },
    });
    expect(validateConfig({ duplicates: {} })).toEqual({ duplicates: {} });
    expect(describeConfigOverrides({ duplicates })).toEqual([
      'duplicates: {"skippedFolders":["dist","generated"]}',
    ]);
  });

  it.each([
    [{ duplicates: [] }, '"duplicates" must be an object'],
    [
      { duplicates: { folders: [] } },
      'unknown duplicates key "folders". Allowed duplicates keys: skippedFolders',
    ],
    [
      { duplicates: { skippedFolders: 'build' } },
      '"duplicates.skippedFolders" must be an array of non-empty strings',
    ],
    [
      { duplicates: { skippedFolders: [''] } },
      '"duplicates.skippedFolders" must be an array of non-empty strings',
    ],
    [
      { duplicates: { skippedFolders: ['src/build'] } },
      '"duplicates.skippedFolders" entries must be folder names without slashes, commas, glob characters or a leading "!": src/build',
    ],
    [
      { duplicates: { skippedFolders: ['**/build/**'] } },
      '"duplicates.skippedFolders" entries must be folder names without slashes, commas, glob characters or a leading "!": **/build/**',
    ],
    [
      { duplicates: { skippedFolders: ['..'] } },
      '"duplicates.skippedFolders" entries must be folder names without slashes, commas, glob characters or a leading "!": ..',
    ],
    [
      { duplicates: { skippedFolders: ['a,b'] } },
      '"duplicates.skippedFolders" entries must be folder names without slashes, commas, glob characters or a leading "!": a,b',
    ],
    [
      { duplicates: { skippedFolders: ['!build'] } },
      '"duplicates.skippedFolders" entries must be folder names without slashes, commas, glob characters or a leading "!": !build',
    ],
    [
      { duplicates: { skippedFolders: ['dist', 'dist'] } },
      '"duplicates.skippedFolders" must not contain duplicates',
    ],
  ])('rejects the duplicates setting %j', (config, message) => {
    expect(() => validateConfig(config)).toThrow(message);
  });

  it('describes overrides in a stable key order', () => {
    expect(describeConfigOverrides({ thresholds: { crapLimit: 12 }, base: 'main' })).toEqual([
      'base: "main"',
      'thresholds: {"crapLimit":12}',
    ]);
  });

  it('keeps the zero-config policy hash and changes it for any override', () => {
    const analyzers = [{ name: 'a', version: '1', configurationHash: 'h' }];

    expect(policyHash(analyzers, [])).toBe(policyHash(analyzers));
    expect(policyHash(analyzers, ['base: "x"'])).not.toBe(policyHash(analyzers));
  });
});

describe('tool precedence', () => {
  it.each([[['nitpicker']], [['project']], [['project', 'nitpicker']], [['nitpicker', 'project']]])(
    'accepts the ordering %j of the project and nitpicker configs',
    (precedence) => {
      const tools = { prettier: { precedence } };
      expect(validateConfig({ tools })).toEqual({ tools });
    },
  );

  it('rejects unknown tools, unknown keys and malformed precedence lists', () => {
    expect(() => validateConfig({ tools: { stylelint: { precedence: ['project'] } } })).toThrow(
      '"tools" names unknown tool "stylelint". Supported tools with this preset: prettier, jscpd, stryker, knip, dependency-cruiser, eslint, typescript, tests',
    );
    expect(() => validateConfig({ tools: { prettier: { config: 'project' } } })).toThrow(
      '"tools.prettier" has unknown key "config"',
    );
    expect(() => validateConfig({ preset: 'java', tools: { pmd: { precedence: [] } } })).toThrow(
      new Error(
        'nitpicker.config.json: "tools.pmd.precedence" must list "project", "nitpicker" or both, each once',
      ),
    );
    expect(() => validateConfig({ tools: [] })).toThrow('"tools" must be an object');
  });

  it.each([[[]], [['project', 'project']], [['workspace']], ['project'], [undefined]])(
    'rejects the malformed precedence %j',
    (precedence) => {
      expect(() => validateConfig({ tools: { prettier: { precedence } } })).toThrow(
        new Error(
          'nitpicker.config.json: "tools.prettier.precedence" must list "project", "nitpicker" or both, each once, highest first',
        ),
      );
    },
  );

  it('lists the tools setting among the config overrides', () => {
    const tools = { prettier: { precedence: ['project', 'nitpicker'] } };
    expect(describeConfigOverrides({ tools })).toEqual([`tools: ${JSON.stringify(tools)}`]);
  });

  it.each(['java', 'kotlin'])(
    'names PMD and Checkstyle with the %s preset, and accepts both layers for each',
    (preset) => {
      const tools = {
        pmd: { precedence: ['project', 'nitpicker'] },
        checkstyle: { precedence: ['project'] },
      };
      const layered = { checkstyle: { precedence: ['nitpicker', 'project'] } };
      expect(validateConfig({ preset, tools })).toEqual({ preset, tools });
      expect(validateConfig({ preset, tools: layered })).toEqual({ preset, tools: layered });
      expect(() =>
        validateConfig({ preset, tools: { prettier: { precedence: ['project'] } } }),
      ).toThrow(
        `"tools" names unknown tool "prettier". Supported tools with this preset: pmd, checkstyle, spotbugs, errorprone, pit, tests${preset === 'kotlin' ? ', ktlint, ktfmt, detekt' : ''}, jscpd`,
      );
    },
  );

  it('keeps PMD and Checkstyle out of the TypeScript and Python presets', () => {
    const tools = { pmd: { precedence: ['project'] } };
    expect(() => validateConfig({ tools })).toThrow(
      new Error(
        'nitpicker.config.json: "tools" names unknown tool "pmd". Supported tools with this preset: prettier, jscpd, stryker, knip, dependency-cruiser, eslint, typescript, tests',
      ),
    );
    expect(() => validateConfig({ preset: 'python', tools })).toThrow(
      new Error(
        'nitpicker.config.json: "tools" names unknown tool "pmd". Supported tools with this preset: ruff, black, pyright, mypy, mutmut, coverage, tests, jscpd',
      ),
    );
  });
});

describe('strict exceptions', () => {
  const exception = {
    rule: 'nitpicker/preserve-error-cause',
    paths: ['src/legacy/**'],
    reason: 'Legacy module rewrites errors on purpose until the migration lands',
  };

  it('accepts an exception and a layout override', () => {
    const config = { exceptions: [exception], layout: { sourceRoots: ['lib'] } };
    expect(validateConfig(config)).toEqual(config);
  });

  it.each([
    [{ exceptions: exception }, /"exceptions" must be an array/],
    [{ exceptions: [{ ...exception, reason: undefined }] }, /reason" is required/],
    [{ exceptions: [{ ...exception, reason: '  ' }] }, /reason" is required/],
    [{ exceptions: [{ ...exception, paths: [] }] }, /at least one path glob/],
    [{ exceptions: [{ ...exception, paths: 'src/**' }] }, /paths" must be an array/],
    [{ exceptions: [{ ...exception, rule: '' }] }, /rule" must be a non-empty rule id/],
    [{ exceptions: [{ ...exception, extra: 1 }] }, /unknown key "extra"/],
    [{ layout: { sourceRoot: ['lib'] } }, /unknown layout key "sourceRoot"/],
    [{ layout: { sourceRoots: 'lib' } }, /"layout.sourceRoots" must be an array/],
  ])('rejects %j', (config, message) => {
    expect(() => validateConfig(config)).toThrow(message);
  });

  it('reports each exception and layout override and changes the policy hash', () => {
    const plain = describeConfigOverrides({});
    const withException = describeConfigOverrides({ exceptions: [exception] });
    const withLayout = describeConfigOverrides({ layout: { sourceRoots: ['lib'] } });
    expect(withException).toEqual([`exception: ${JSON.stringify(exception)}`]);
    expect(withLayout).toEqual(['layout: {"sourceRoots":["lib"]}']);
    const hashes = [plain, withException, withLayout].map((overrides) => policyHash([], overrides));
    expect(new Set(hashes).size).toBe(3);
  });
});
