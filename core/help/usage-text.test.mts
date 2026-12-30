import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { runCli } from '../cli.mts';
import { COMPARISON_OPTIONS, parseArguments } from '../command/arguments.mts';
import { CACHE_PUBLISH_OPTIONS } from '../command/cache.mts';
import { writeFiles } from '../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../diff/git/test-support/git-repository.mts';
import { AGGREGATE_OPTIONS } from '../diff/sharding/arguments.mts';
import { packageVersion } from './package-version.mts';
import {
  AGGREGATE_FLAGS,
  CACHE_PUBLISH_FLAGS,
  COMMANDS,
  FLAGS,
  INIT_FLAGS,
  INIT_USAGE_TEXT,
} from './usage-text.mts';
import { fieldOf, textOf } from '../../shared/values/readers.mts';
import { docsUrl } from '../../shared/messages/docs-url.mts';
import { loadLanguages } from '../languages/language-table.mts';

await loadLanguages(['java', 'python', 'go']);
const { temporaryRoot, createGitRepository } = useGitFixtures();
const MANIFEST = new URL('../../package.json', import.meta.url);
const PAIRED: Readonly<Record<string, string[]>> = {
  '--shard-count': ['--shard-index', '0'],
  '--shard-index': ['--shard-count', '2'],
};
const USAGE_LINK = docsUrl('docs/usage.md', undefined);
const EXPECTED_USAGE_HEAD = [
  'Usage: nitpicker [<path>...] [--base <ref>] [--output <dir>] [--all [--fix --rule <tool/rule>] | --fix [--dry-run] [--verify narrow|full]] [--analyzer <name>]...',
  '                 [--rule <substring>]... [--label <label>]... [--project <path>]... [--jobs <n>] [--details]',
  '                 [--json] [--metrics] [--quick] [--staged] [--shard-count <n> --shard-index <i>] [--defer-exit] [--no-cache]',
  '                 [--help] [--version]',
  '       nitpicker init [--agents-md] [--ci github] [--help]',
  '       nitpicker aggregate --input-root <dir> --shard-count <n> [--output <dir>] [--policy-root <dir>] [--details]',
  '       nitpicker cache publish [--analyzer <name>]... [--shard-count <n> --shard-index <i>] [--help]',
  '       nitpicker changelog [<version>]',
  '       nitpicker base [--base <ref>]',
  '       nitpicker doctor [--help]',
  '       nitpicker projects [--base <ref>] [--all] [--project <path>]... [--json] [--help]',
  '       nitpicker show [--all] [--rule <substring>]... [--path <path>] [--details] [--output <dir>]',
  '       nitpicker explain <tool/rule>...',
  '       nitpicker rules [--preset <name>] [--tool <name>] [--label <label>]... [--fixable]',
  '',
  'Commands (nitpicker <command> --help lists its options):',
  '  nitpicker                Compare your changes with the merge base and fail on the problems they add.',
  '  nitpicker init           Detect the project and set it up: config, install command, agent skill.',
  '  nitpicker aggregate      Combine the reports of sharded runs into one result.',
  '  nitpicker cache publish  Upload the findings of HEAD to the remote cache.',
  '  nitpicker changelog      Print what changed in a version, from the changelog of the package.',
  '  nitpicker base           Print the base ref a run would compare with.',
  '  nitpicker doctor         Check what a run would find, replace or skip, without running it.',
  '  nitpicker projects       List the projects of a monorepo and the ones a run would check.',
  '  nitpicker show           Print the summary of the last run again, filtered, without running anything.',
  '  nitpicker explain        Print what the rule reference says about the rules named.',
  '  nitpicker rules          List the rules the preset of the project reports.',
  '',
  'Options:',
  '  --all                   Report every finding in the checkout, with no baseline.',
  '  --base <ref>            Compare against this ref instead of the detected base.',
  '  --fix                   Apply the fixers of the preset to the changed files, then compare (--all --rule: every file).',
  '  --dry-run               With --fix: write fix.patch and fixes.json to the output folder and change no file.',
  '  --verify <narrow|full>  With --fix: re-run the analyzers of the fixed rules (narrow, default) or the whole gate (full) and undo a recipe that makes things worse.',
  '  --analyzer <name>       Run only this analyzer (repeatable).',
  '  --rule <substring>      List the findings whose rule matches; with --fix, apply only the fixes of tool/rule (repeatable).',
  '  --label <label>         Run only the checks that can report these labels and list only such findings (repeatable).',
  '  --project <path>        In a monorepo, run only this project: folder, package name or quoted glob (repeatable).',
  '  --jobs <n>              In a monorepo, run up to n projects at once (default: by project size).',
  '  --details               Print every new and held finding with its full message.',
  '  --json                  Print one compact JSON result on stdout instead of the summary.',
  '  --metrics               With --all: also report the metric of every function, module and package.',
  '  --quick                 Run only the fast checks and skip the tests and what builds on them.',
  '  --staged                Judge the git index (what the next commit would contain), not the working tree.',
  '  --output <dir>          Write the reports to this directory.',
  '  --shard-count <n>       Split the analyzers over n jobs (with --shard-index).',
  '  --shard-index <i>       Run shard i of the split (0 to n-1).',
  '  --defer-exit            Exit 0 after writing the reports; for shard jobs before aggregate.',
  '  --no-cache              Do not read or write the findings cache.',
  '  --help                  Print this help.',
  '  --version               Print the installed nitpicker version.',
  '',
];

function exampleLines(analyzer: string) {
  const rows = [
    ['nitpicker', 'check your change against the detected base'],
    ['nitpicker --base origin/release', 'check it against a given base'],
    ['nitpicker --fix', 'apply the fixes nitpicker knows, then check'],
    [`nitpicker --analyzer ${analyzer}`, 'iterate on one analyzer; finish with a plain nitpicker'],
    [
      'nitpicker --label performance',
      'focus on one kind of finding; finish with a plain nitpicker',
    ],
    ['nitpicker src/orders/order.ts', 'gate your change to one file'],
    ['nitpicker --all src/orders', 'show every finding in one folder'],
  ];
  const width = Math.max(...rows.map(([command = '']) => command.length));
  return rows.map(([command = '', text]) => `  ${command.padEnd(width)}  ${text ?? ''}`);
}

function expectedUsage(analyzerLines: string[], analyzer: string) {
  return [
    ...EXPECTED_USAGE_HEAD,
    ...analyzerLines,
    '',
    'Labels (for --label; kinds match any, frameworks narrow them):',
    '  kinds: bug, security, performance, reliability, simplification, maintainability, tests, style',
    '  frameworks: spring, react, persistence, async',
    '',
    'Exit codes: 0 pass; 1 new findings or failing tests; 2 tool error or invalid input (not a pass).',
    'Reports: reports/quality/diff/ (--all: reports/quality/snapshot/, or --output <dir>). Read',
    'new-findings.json (--all: findings.json) first, then report.txt. nitpicker show prints the last',
    'run again, filtered by --rule or --path, without running it.',
    '',
    'Examples:',
    ...exampleLines(analyzer),
    'Paths limit the findings shown and gate the run; the analysis still covers the whole project.',
    '',
    `Start a new project with nitpicker init. Reference: ${USAGE_LINK ?? ''}`,
    '',
  ].join('\n');
}

const TYPESCRIPT_ANALYZERS = [
  'Analyzers of the typescript preset (for --analyzer):',
  '  eslint-lint, eslint-errors, eslint-logging, eslint-module-effects, entry-points, prettier-format,',
  '  typescript-typecheck, dependency-architecture, coding-standards, coupling, test-runtime,',
  '  structure, duplicates, dead-code, coverage, test-console, crap, mutation, repository-hygiene',
];
const EXPECTED_USAGE = expectedUsage(TYPESCRIPT_ANALYZERS, 'eslint-lint');
const EXPECTED_INIT_USAGE = [
  'Usage: nitpicker init [--agents-md] [--ci github] [--help]',
  '',
  'Detects the language, build tool, test runner and package manager, writes a minimal',
  'nitpicker.config.json, and prints the missing peers, the agent skill to install and the',
  'command to run. It never overwrites a file: when an existing file needs a change, it prints',
  'the diff and exits 1. It exits 0 when everything is set up, and 2 when it cannot run (no',
  'project, no Git repository, Node.js older than the package needs, a folder, file or link in',
  'the way of a file it writes, or an unknown argument).',
  '',
  'Options:',
  '  --agents-md  Append the agent guidance snippet to AGENTS.md (CLAUDE.md if only that exists).',
  '  --ci github  Write a GitHub Actions workflow that runs nitpicker on pull requests.',
  '  --help       Print this help.',
  '',
].join('\n');
const EXPECTED_AGGREGATE_USAGE = [
  'Usage: nitpicker aggregate --input-root <dir> --shard-count <n> [--output <dir>] [--policy-root <dir>] [--details]',
  '',
  'Combines the reports of the shard jobs (run with --shard-count, --shard-index and --defer-exit)',
  'into one result, with the exit codes of a normal run.',
  '',
  'Options:',
  '  --input-root <dir>   Read the shard reports from <dir>/0 to <dir>/n-1.',
  '  --shard-count <n>    The number of shards the run was split into.',
  '  --output <dir>       Write the combined reports here (default reports/quality/diff/combined).',
  '  --policy-root <dir>  Read the analyzer configuration from this folder, not the head commit.',
  '  --details            Print every new and held finding with its full message.',
  '  --help               Print this help.',
  '',
].join('\n');
const EXPECTED_CACHE_PUBLISH_USAGE = [
  'Usage: nitpicker cache publish [--analyzer <name>]... [--shard-count <n> --shard-index <i>] [--help]',
  '',
  'Analyzes the committed HEAD tree and uploads its findings to the remote cache',
  '(NITPICKER_CACHE_URL), so later branches reuse them as their base.',
  '',
  'Options:',
  '  --analyzer <name>  Publish only this analyzer (repeatable).',
  '  --shard-count <n>  Split the analyzers over n jobs (with --shard-index).',
  '  --shard-index <i>  Publish shard i of the split (0 to n-1).',
  '  --help             Print this help.',
  '',
].join('\n');

function runIn(currentProjectRoot: string, ...cliArguments: string[]) {
  return runWith({ currentProjectRoot }, ...cliArguments);
}

async function runWith(cli: object, ...cliArguments: string[]) {
  let stdoutText = '';
  let stderrText = '';
  const exitCode = await runCli({
    ...cli,
    arguments_: cliArguments,
    stdout: { write: (text: string) => (stdoutText += text) },
    stderr: { write: (text: string) => (stderrText += text) },
  });
  return { exitCode, stdoutText, stderrText };
}

function parseError(text: string) {
  try {
    JSON.parse(text);
  } catch (error) {
    return fieldOf(error, 'message');
  }
  throw new Error(`${text} parsed`);
}

function projectWith(config?: string, projectFiles: Record<string, string> = {}) {
  const root = temporaryRoot('nitpicker-help-');
  writeFiles(root, {
    ...projectFiles,
    ...(config === undefined ? {} : { 'nitpicker.config.json': config }),
  });
  return root;
}

function run(...cliArguments: string[]) {
  return runIn(projectWith(), ...cliArguments);
}

function byCodeUnit(left: string, right: string) {
  return Number(left > right) - Number(left < right);
}

function flagNames(rows: readonly (readonly string[])[]) {
  return rows.map(([flag = '']) => flag.split(/[ =]/u)[0] ?? '').toSorted(byCodeUnit);
}

const NEEDED_MODES: Readonly<Record<string, string>> = {
  '--dry-run': '--fix',
  '--metrics': '--all',
};

function sampleArguments(flag: string) {
  const [name = '', placeholder] = flag.split(/[ =]/u);
  if (placeholder === undefined) {
    const mode = NEEDED_MODES[name];
    return mode === undefined ? [name] : [mode, name];
  }
  if (name === '--label') {
    return [name, 'bug'];
  }
  if (name === '--verify') {
    return ['--fix', name, 'full'];
  }
  const sample = flag.includes('=') ? [`${name}=abc`] : [name, '1'];
  return [...sample, ...(PAIRED[name] ?? [])];
}

describe('nitpicker --help', () => {
  it('prints the usage, commands, flags, analyzers, exit codes, reports and examples, and exits 0', async () => {
    expect(await run('--help')).toEqual({
      exitCode: 0,
      stdoutText: EXPECTED_USAGE,
      stderrText: '',
    });
  });

  it.each([
    [],
    ['init'],
    ['aggregate'],
    ['cache', 'publish'],
    ['base'],
    ['show'],
    ['explain'],
    ['rules'],
  ])('takes -h as --help after %j', async (...command) => {
    const help = await run(...command, '--help');

    expect(await run(...command, '-h')).toEqual(help);
    expect(help.exitCode).toBe(0);
  });

  it('lists the analyzers of the preset the config names, and uses one in the example', async () => {
    const root = projectWith('{ "preset": "java" }', { 'pom.xml': '<project/>\n' });
    const java = ['Analyzers of the java preset (for --analyzer):', '  java, repository-hygiene'];

    expect((await runIn(root, '--help')).stdoutText).toBe(expectedUsage(java, 'java'));
  });

  it('leaves out disabled analyzers and lists custom ones', async () => {
    const root = projectWith(
      JSON.stringify({
        preset: 'go',
        disable: ['repository-hygiene'],
        analyzers: [{ name: 'house-rules', command: './scripts/house-rules' }],
      }),
      { 'go.mod': 'module example.com/help\n' },
    );
    const go = ['Analyzers of the go preset (for --analyzer):', '  go, mutation, house-rules'];

    expect((await runIn(root, '--help')).stdoutText).toBe(expectedUsage(go, 'go'));
  });

  it('lists the analyzers of the project a run would check, not of a config further up', async () => {
    const { root } = createGitRepository({
      'nitpicker.config.json': '{ "preset": "go" }',
      'go.mod': 'module example.com/help\n',
      'packages/app/package.json': '{}',
    });
    const go = [
      'Analyzers of the go preset (for --analyzer):',
      '  go, mutation, repository-hygiene',
    ];

    expect({
      top: (await runIn(root, '--help')).stdoutText,
      app: (await runIn(path.join(root, 'packages/app'), '--help')).stdoutText,
      byPath: (await runWith({ workingDirectory: root }, 'packages/app', '--help')).stdoutText,
    }).toEqual({ top: expectedUsage(go, 'go'), app: EXPECTED_USAGE, byPath: EXPECTED_USAGE });
  });

  it('still prints the help when the config cannot be read, and says why the analyzers are missing', async () => {
    const root = projectWith('{ "preset": ');
    const { exitCode, stdoutText } = await runIn(root, '--help');

    const reason = parseError('{ "preset": ');

    expect({ exitCode, stdoutText }).toEqual({
      exitCode: 0,
      stdoutText: expectedUsage(
        [`Analyzers: not listed (nitpicker.config.json is not valid JSON: ${textOf(reason)})`],
        '<name>',
      ),
    });
  });

  it('links the usage page of the checkout it runs from', () => {
    expect(USAGE_LINK).toBe('https://github.com/jhonDoe15/nitpicker/blob/main/docs/usage.md');
  });

  it('lists every command with its description', () => {
    expect(COMMANDS.map(([name]) => name)).toEqual([
      'nitpicker',
      'nitpicker init',
      'nitpicker aggregate',
      'nitpicker cache publish',
      'nitpicker changelog',
      'nitpicker base',
      'nitpicker doctor',
      'nitpicker projects',
      'nitpicker show',
      'nitpicker explain',
      'nitpicker rules',
    ]);
  });

  it('lists exactly the flags each command parses', () => {
    expect(flagNames(FLAGS)).toEqual(COMPARISON_OPTIONS.toSorted());
    expect(flagNames(INIT_FLAGS)).toEqual(['--agents-md', '--ci', '--help']);
    expect(flagNames(AGGREGATE_FLAGS)).toEqual(AGGREGATE_OPTIONS.toSorted());
    expect(flagNames(CACHE_PUBLISH_FLAGS)).toEqual(CACHE_PUBLISH_OPTIONS.toSorted());
  });

  it.each(FLAGS)('parses %s in the form the help shows', (flag) => {
    expect(() => parseArguments(sampleArguments(flag))).not.toThrow();
  });

  it('describes every flag in one sentence', () => {
    const rows = [...FLAGS, ...INIT_FLAGS, ...AGGREGATE_FLAGS, ...CACHE_PUBLISH_FLAGS];
    const notOneSentence = rows.filter(([, description]) => !/^[A-Z][^\n]*\.$/u.test(description));

    expect(notOneSentence).toEqual([]);
  });
});

describe('the help of each command', () => {
  it('describes the init flags in init --help', async () => {
    expect(INIT_USAGE_TEXT).toBe(EXPECTED_INIT_USAGE);
    expect(await run('init', '--help')).toEqual({
      exitCode: 0,
      stdoutText: EXPECTED_INIT_USAGE,
      stderrText: '',
    });
  });

  it('names the public command in aggregate --help', async () => {
    expect(await run('aggregate', '--help')).toEqual({
      exitCode: 0,
      stdoutText: EXPECTED_AGGREGATE_USAGE,
      stderrText: '',
    });
  });

  it('prints the help of cache publish and exits 0', async () => {
    const expected = { exitCode: 0, stdoutText: EXPECTED_CACHE_PUBLISH_USAGE, stderrText: '' };

    expect(await run('cache', 'publish', '--help')).toEqual(expected);
    expect(await run('cache', '--help')).toEqual(expected);
  });

  it('refuses a flag that cache publish does not take', async () => {
    expect(await run('cache', 'publish', '--rule', 'x')).toEqual({
      exitCode: 2,
      stdoutText: '',
      stderrText:
        'nitpicker failed: Unknown argument: --rule. Usage: nitpicker cache publish' +
        ' [--analyzer <name>]... [--shard-count <n> --shard-index <i>]\n',
    });
  });
});

describe('nitpicker --version', () => {
  it('prints the version of package.json', async () => {
    const version = fieldOf(JSON.parse(readFileSync(MANIFEST, 'utf8')), 'version');

    expect(await run('--version')).toEqual({
      exitCode: 0,
      stdoutText: `${textOf(version)}\n`,
      stderrText: '',
    });
    expect(packageVersion()).toBe(version);
  });

  it('reads the version of the package folder it is given', () => {
    const root = temporaryRoot('nitpicker-version-');
    writeFiles(root, { 'package.json': '{"version":"9.9.9"}' });

    expect(packageVersion(root)).toBe('9.9.9');
  });

  it('is accepted next to other flags and loses to --help', async () => {
    expect((await run('--all', '--version')).stdoutText).toBe(`${packageVersion()}\n`);
    expect((await run('--help', '--version')).stdoutText).toBe(EXPECTED_USAGE);
    expect((await run('-h', '--version')).stdoutText).toBe(EXPECTED_USAGE);
  });
});
