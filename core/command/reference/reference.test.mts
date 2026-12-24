import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { runCli as nitpickerCli } from '../../cli.mts';
import { captureOutput } from '../../diff/reporting/test-support/output-capture.mts';
import { useCliFixtures } from '../test-support/cli-harness.mts';
import { docsUrl } from '../../../shared/messages/docs-url.mts';
import { readReferenceEntries } from '../../../shared/reference/store.mts';
import { presetAnalyzers } from '../../configuration/preset-analyzers.mts';
import { runExplainCommand } from './reference.mts';
import { loadLanguages, DEFAULT_PRESET } from '../../languages/language-table.mts';

await loadLanguages([DEFAULT_PRESET, 'java', 'python', 'go']);

const { makeTemporaryRoot, runCli } = useCliFixtures(nitpickerCli);

const EXPLAIN_USAGE = 'Usage: nitpicker explain <tool/rule>...\n';
const RULES_USAGE =
  'Usage: nitpicker rules [--preset <typescript|javascript|java|kotlin|python|go|rust>] [--tool <name>] [--label <label>]... [--fixable]\n';
const ENTRIES = readReferenceEntries();
const SAMPLES = [
  'crap/crap-score-limit',
  'detekt/detekt.style.MagicNumber',
  'eslint/@typescript-eslint/no-explicit-any',
  'eslint/no-undef',
  'pmd/UnusedLocalVariable',
  'ruff/F401',
  'structure/function-lines-limit',
];

function run(
  commandArguments: readonly string[],
  projectFiles: Readonly<Record<string, string>> = {},
) {
  const root = makeTemporaryRoot('nitpicker-reference-cli-');
  for (const [name, contents] of Object.entries(projectFiles)) {
    writeFileSync(path.join(root, name), contents);
  }
  const output = captureOutput();
  const exitCode = runCli({
    arguments_: commandArguments,
    currentProjectRoot: root,
    environment: {},
    stdout: output.stdout,
    stderr: output.stderr,
  });
  return { exitCode, stdout: output.stdoutText, stderr: output.stderrText };
}

const config = (fields: object) => ({ 'nitpicker.config.json': JSON.stringify(fields) });
const lineOf = (stdout: string, label: string) =>
  stdout.split('\n').find((line) => line.startsWith(`${label}: `));
const listedIds = (stdout: string) =>
  stdout
    .split('\n')
    .slice(1)
    .filter((line) => line !== '')
    .map((line) => line.split('  ')[0] ?? '');
const samplesIn = (ids: readonly string[]) => SAMPLES.filter((id) => ids.includes(id));

function idsReportedBy(preset: string, disabled: readonly string[] = []) {
  const enabled = presetAnalyzers({ preset }, undefined, {})
    .map(({ name }) => name)
    .filter((name) => !disabled.includes(name));
  return ENTRIES.filter(({ analyzers }) => {
    const names = analyzers[preset];
    return (
      names !== undefined && (names.length === 0 || names.some((name) => enabled.includes(name)))
    );
  }).map(({ id }) => id);
}

describe('nitpicker explain', () => {
  it('leaves out the links to pages of a package that names no repository', () => {
    const linesWith = (options: { readonly docsRoot?: () => undefined }) => {
      const output = captureOutput();
      const commandArguments = ['structure/function-lines-limit'];
      runExplainCommand({
        commandArguments,
        environment: {},
        stdout: output.stdout,
        stderr: output.stderr,
        ...options,
      });
      return lineOf(output.stdoutText, 'Reference');
    };

    expect(linesWith({ docsRoot: () => undefined })).toBeUndefined();
    expect(linesWith({})).toMatch(/^Reference: https:/u);
  });

  it('prints the whole entry of a rule', () => {
    expect(run(['explain', 'structure/function-lines-limit'])).toEqual({
      exitCode: 0,
      stderr: '',
      stdout: [
        'structure/function-lines-limit',
        'A function longer than the limit.',
        '',
        'Labels: maintainability',
        'Order: a broad pattern rule: reports list its findings after those of targeted rules, before style',
        'Presets: TypeScript, JavaScript, Java, Kotlin, Python, Go and Rust',
        'Analyzers: structure (TypeScript, JavaScript and Rust); java (Java); kotlin (Kotlin); python (Python); go (Go)',
        'Why it is on: Long functions hide several jobs in one place; agents grow them instead of splitting them.',
        'Allowed form: Split it into functions named for what each part does and put new code in a new function. A function, file or class already over its limit may be edited as long as the change does not make it worse.',
        'Fix: None: fix it by hand.',
        'Threshold: more than 50 lines; a function inside one already over the limit is not reported again',
        'Exception: If this is intended, add {"rule":"function-lines-limit","paths":["<path>"],"function":"<function>","reason":"..."} to "exceptions" in nitpicker.config.json.',
        `Checks catalog: ${docsUrl('spec/checks.md') ?? ''}`,
        `Reference: ${docsUrl('docs/rules/checks.md', 'structure-function-lines-limit') ?? ''}`,
        '',
      ].join('\n'),
    });
  });

  it.each([
    [
      'eslint-lint/@typescript-eslint/no-explicit-any',
      'eslint/@typescript-eslint/no-explicit-any',
      'TypeScript and JavaScript',
      '{"rule":"@typescript-eslint/no-explicit-any","paths":["<path>"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
      ['typescript-eslint', 'eslint-typescript-eslint-no-explicit-any'],
    ],
    [
      'eslint/no-undef',
      'eslint/no-undef',
      'JavaScript',
      '{"rule":"no-undef","paths":["<path>"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
      ['typescript-eslint', 'eslint-no-undef'],
    ],
    [
      'pmd/UnusedLocalVariable',
      'pmd/UnusedLocalVariable',
      'Java and Kotlin',
      [
        '{"rule":"pmd/UnusedLocalVariable","paths":["<path>"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
        'The message gives no exception route because the flagged code is a defect or has one exact fix;',
        'an entry still lifts it if a reviewer agrees.',
      ].join(' '),
      ['java-pmd', 'pmd-unusedlocalvariable'],
    ],
    [
      'detekt/detekt.style.MagicNumber',
      'detekt/detekt.style.MagicNumber',
      'Kotlin',
      '{"rule":"detekt.style.MagicNumber","paths":["<path>"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
      ['kotlin-detekt', 'detekt-detekt-style-magicnumber'],
    ],
    [
      'ruff/F401',
      'ruff/F401',
      'Python',
      '{"rule":"F401","paths":["<path>"],"reason":"..."} to "python.exceptions" in nitpicker.config.json.',
      ['python-ruff', 'ruff-f401'],
    ],
  ])('describes %s for its preset', (name, id, presets, exception, [page, anchor]) => {
    const { exitCode, stdout, stderr } = run(['explain', name]);

    expect({ exitCode, stderr, firstLine: stdout.split('\n')[0] }).toEqual({
      exitCode: 0,
      stderr: '',
      firstLine: id,
    });
    expect(lineOf(stdout, 'Presets')).toBe(`Presets: ${presets}`);
    expect(lineOf(stdout, 'Exception')).toBe(`Exception: If this is intended, add ${exception}`);
    expect(stdout.split('\n').filter((line) => line.includes('`'))).toEqual([]);
    expect(lineOf(stdout, 'Reference')).toBe(
      `Reference: ${docsUrl(`docs/rules/${page ?? ''}.md`, anchor) ?? ''}`,
    );
  });

  it('names the React version a rule applies from', () => {
    const { stdout } = run(['explain', 'react-x/refs']);

    expect(lineOf(stdout, 'Scope')).toBe(
      'Scope: A TypeScript or JavaScript project with React: react in package.json or react.enabled. Only from React 18: on an older React (installed, then lockfile, then the declared range) its findings are descriptive and say they apply when you upgrade.',
    );
  });

  it('describes a rule named without its tool and a family of rules by the name a finding prints', () => {
    expect(run(['explain', 'F401']).stdout.split('\n')[0]).toBe('ruff/F401');
    expect(run(['explain', 'mypy/attr-defined']).stdout.split('\n')[0]).toBe('mypy/<error code>');
    const headings = run(['explain', 'MagicNumber'])
      .stdout.split('\n')
      .filter((line) => /^[a-z]+\/\S+$/u.test(line));

    expect(headings).toEqual(['checkstyle/MagicNumber', 'detekt/detekt.style.MagicNumber']);
  });

  it.each(['coverage', 'mutation', 'duplicates'])(
    'explains the %s check by listing its rules',
    (check) => {
      const { exitCode, stdout } = run(['explain', check]);
      const rules = ENTRIES.filter(({ page, tool }) => page === 'checks' && tool === check);

      expect(exitCode).toBe(0);
      expect(stdout.split('\n').slice(0, 2)).toEqual([
        check,
        'A check nitpicker runs itself. Its rules (nitpicker explain <rule> describes one):',
      ]);
      expect(
        stdout
          .split('\n')
          .filter((line) => line.startsWith('  '))
          .map((line) => line.trim().split('  ')[0]),
      ).toEqual(rules.map(({ id }) => id));
      expect(lineOf(stdout, 'Checks catalog')).toBe(
        `Checks catalog: ${docsUrl('spec/checks.md', 'quality-area-checks') ?? ''}`,
      );
    },
  );

  it('describes each rule named, with a blank line between entries', () => {
    const both = run(['explain', 'ruff/F401', 'pmd/UnusedLocalVariable']);

    expect(both.exitCode).toBe(0);
    expect(both.stdout).toBe(
      `${run(['explain', 'ruff/F401']).stdout}\n${run(['explain', 'pmd/UnusedLocalVariable']).stdout}`,
    );
  });

  it('fails with the closest rules for an unknown rule', () => {
    expect(run(['explain', 'pmd/UnusedLocalVarable'])).toEqual({
      exitCode: 1,
      stdout: '',
      stderr:
        'nitpicker: unknown rule "pmd/UnusedLocalVarable". Closest: pmd/UnusedLocalVariable, pmd/UnusedFormalParameter. Run nitpicker rules to list the rules.\n',
    });
  });

  it('fails without suggestions when nothing is close, still describing the rules it knows', () => {
    expect(run(['explain', 'ruff/F401', 'zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz'])).toEqual({
      exitCode: 1,
      stdout: run(['explain', 'ruff/F401']).stdout,
      stderr:
        'nitpicker: unknown rule "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz". Run nitpicker rules to list the rules.\n',
    });
  });

  it('prints its usage for --help and fails on no rule or an unknown option', () => {
    expect(run(['explain', '--help'])).toEqual({ exitCode: 0, stdout: EXPLAIN_USAGE, stderr: '' });
    expect(run(['explain'])).toEqual({ exitCode: 2, stdout: '', stderr: EXPLAIN_USAGE });
    expect(run(['explain', '--all'])).toEqual({ exitCode: 2, stdout: '', stderr: EXPLAIN_USAGE });
  });
});

const AUTOMATIC = 'Fix: Automatic: nitpicker --fix removes the finding.';

describe('nitpicker explain, fix line', () => {
  it.each([
    ['checkstyle/UpperEll', 'Fix: Automatic in Java, none in Kotlin.'],
    ['prettier-format/prettier/prettier', AUTOMATIC],
    ['pmd/UnusedLocalVariable', 'Fix: None: fix it by hand.'],
    ['eslint/@typescript-eslint/consistent-type-imports', AUTOMATIC],
    ['eslint/no-undef', 'Fix: None: fix it by hand.'],
    ['ruff/F401', AUTOMATIC],
    ['ruff/F841', 'Fix: None: fix it by hand.'],
  ])('says what --fix does about %s', (name, line) => {
    const { exitCode, stdout } = run(['explain', name]);

    expect(exitCode).toBe(0);
    expect(stdout.split('\n')).toContain(line);
  });
});

describe('nitpicker rules', () => {
  it('lists the rules of the TypeScript preset by default, one line each with the first sentence', () => {
    const { exitCode, stdout } = run(['rules']);
    const expected = idsReportedBy(DEFAULT_PRESET);

    expect(exitCode).toBe(0);
    expect(stdout.split('\n')[0]).toBe(
      `TypeScript preset: ${String(expected.length)} rules. nitpicker explain <tool/rule> describes one.`,
    );
    expect(listedIds(stdout)).toEqual(expected);
    expect(samplesIn(listedIds(stdout))).toEqual([
      'crap/crap-score-limit',
      'eslint/@typescript-eslint/no-explicit-any',
      'structure/function-lines-limit',
    ]);
    expect(
      stdout
        .split('\n')
        .find((line) => line.startsWith('eslint/@typescript-eslint/no-explicit-any ')),
    ).toBe('eslint/@typescript-eslint/no-explicit-any  Disallow the any type');
  });

  it.each([
    [
      'java',
      ['crap/crap-score-limit', 'pmd/UnusedLocalVariable', 'structure/function-lines-limit'],
    ],
    [
      'kotlin',
      [
        'crap/crap-score-limit',
        'detekt/detekt.style.MagicNumber',
        'pmd/UnusedLocalVariable',
        'structure/function-lines-limit',
      ],
    ],
    ['python', ['crap/crap-score-limit', 'ruff/F401', 'structure/function-lines-limit']],
    [
      'javascript',
      [
        'crap/crap-score-limit',
        'eslint/@typescript-eslint/no-explicit-any',
        'eslint/no-undef',
        'structure/function-lines-limit',
      ],
    ],
  ])('lists the rules of the %s preset with --preset', (preset, samples) => {
    const ids = listedIds(run(['rules', '--preset', preset]).stdout);

    expect(ids).toEqual(idsReportedBy(preset));
    expect(samplesIn(ids)).toEqual(samples);
  });

  it('narrows the list to one tool', () => {
    const ids = listedIds(run(['rules', '--preset', 'java', '--tool', 'checkstyle']).stdout);

    expect(ids).toEqual(idsReportedBy('java').filter((id) => id.startsWith('checkstyle/')));
    expect(ids.length).toBeGreaterThan(10);
  });

  it('narrows the list to the rules with the labels, kinds matching any and frameworks narrowing', () => {
    const labelsOf = new Map(ENTRIES.map(({ id, labels }) => [id, labels]));
    const performance = run(['rules', '--preset', 'java', '--label', 'performance']);
    const springBugs = listedIds(
      run(['rules', '--preset', 'java', '--label', 'bug', '--label=spring']).stdout,
    );

    const performanceIds = idsReportedBy('java').filter((id) =>
      (labelsOf.get(id) ?? []).includes('performance'),
    );

    expect(performance.stdout.split('\n')[0]).toBe(
      `Java preset: ${String(performanceIds.length)} rules labeled performance. nitpicker explain <tool/rule> describes one.`,
    );
    expect(listedIds(performance.stdout)).toEqual(performanceIds);
    expect(springBugs.slice(0, 2)).toEqual([
      'archunit/spring-request-state',
      'archunit/spring-scope-capture',
    ]);
    expect(
      springBugs.filter(
        (id) => !['bug', 'spring'].every((label) => (labelsOf.get(id) ?? []).includes(label)),
      ),
    ).toEqual([]);
  });

  it('refuses an unknown label', () => {
    const { exitCode, stderr } = run(['rules', '--label', 'perf']);

    expect(exitCode).toBe(2);
    expect(stderr).toBe(
      'nitpicker failed: Unknown --label: perf. Did you mean performance? Known labels: bug, security, performance, reliability, simplification, maintainability, tests, style, spring, react, persistence, async.\n',
    );
  });

  it('uses the preset of the project config', () => {
    const { stdout } = run(['rules'], config({ preset: 'python' }));

    expect(listedIds(stdout)).toEqual(idsReportedBy('python'));
  });

  it('leaves out the rules of the analyzers the project disables', () => {
    const disable = ['crap', 'eslint-lint'];
    const ids = listedIds(run(['rules'], config({ preset: DEFAULT_PRESET, disable })).stdout);

    expect(ids).toEqual(idsReportedBy(DEFAULT_PRESET, disable));
    expect(samplesIn(ids)).toEqual(['structure/function-lines-limit']);
  });

  it('does not apply the config disable list to another preset', () => {
    const ids = listedIds(
      run(['rules', '--preset', 'python'], config({ preset: DEFAULT_PRESET, disable: ['python'] }))
        .stdout,
    );

    expect(ids).toEqual(idsReportedBy('python'));
  });

  it('lists only the rules --fix fixes, with how, for --fixable', () => {
    const { stdout } = run(['rules', '--preset', 'java', '--fixable']);
    const ids = listedIds(stdout);

    expect(stdout.split('\n')[0]).toBe(
      `Java preset: ${String(ids.length)} fixable rules. nitpicker explain <tool/rule> describes one.`,
    );
    const reported = new Set(idsReportedBy('java'));
    expect(ids).toEqual(
      ENTRIES.filter(
        ({ id, fix }) => reported.has(id) && ['automatic', 'review'].includes(fix?.['java'] ?? ''),
      ).map(({ id }) => id),
    );
    expect(
      ids.filter((id) =>
        ['checkstyle/UpperEll', 'google-java-format/format', 'pmd/UnusedLocalVariable'].includes(
          id,
        ),
      ),
    ).toEqual(['checkstyle/UpperEll', 'google-java-format/format']);
    const upperEll = stdout.split('\n').find((line) => line.startsWith('checkstyle/UpperEll  '));
    expect(upperEll).toMatch(/^checkstyle\/UpperEll {2}.* \[automatic\]$/u);
  });

  it('lists the fixable rules of the project preset and narrows them by tool', () => {
    const python = listedIds(run(['rules', '--fixable'], config({ preset: 'python' })).stdout);

    expect(python.filter((id) => ['ruff-format/format', 'ruff/F841'].includes(id))).toEqual([
      'ruff-format/format',
    ]);
    expect(listedIds(run(['rules', '--fixable', '--tool', 'checkstyle']).stdout)).toEqual([]);
    const detekt = listedIds(
      run(['rules', '--preset', 'kotlin', '--fixable', '--tool', 'detekt']).stdout,
    );
    expect(detekt.includes('detekt/detekt.style.NewLineAtEndOfFile')).toBe(true);
    expect(detekt.includes('detekt/detekt.style.MagicNumber')).toBe(false);
  });

  it('suggests no rule for a name close to none', () => {
    expect(run(['explain', 'zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz']).stderr).toBe(
      'nitpicker: unknown rule "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz". Run nitpicker rules to list the rules.\n',
    );
  });

  it('fails on an unknown preset and on a bad option, and prints usage for --help', () => {
    expect(run(['rules', '--preset', 'cobol'])).toEqual({
      exitCode: 2,
      stdout: '',
      stderr: `nitpicker: --preset got "cobol". Presets: typescript, javascript, java, kotlin, python, go, rust.\n${RULES_USAGE}`,
    });
    expect(listedIds(run(['rules', '--preset=java']).stdout)).toEqual(idsReportedBy('java'));
    expect(run(['rules', '--preset='])).toEqual({
      exitCode: 2,
      stdout: '',
      stderr: `nitpicker: --preset requires a value.\n${RULES_USAGE}`,
    });
    expect(run(['rules', '--preset'])).toEqual({
      exitCode: 2,
      stdout: '',
      stderr: `nitpicker: --preset requires a value.\n${RULES_USAGE}`,
    });
    expect(run(['rules', '--bogus'])).toEqual({ exitCode: 2, stdout: '', stderr: RULES_USAGE });
    expect(run(['rules', '--help'])).toEqual({ exitCode: 0, stdout: RULES_USAGE, stderr: '' });
  });

  it('lists the message forms of a rule as an indented list', () => {
    const { stdout } = run(['explain', 'coding-standards/doc-comment-content']);
    const lines = stdout.split('\n');
    const forms = lines.slice(lines.indexOf('Allowed forms by message:') + 1);

    expect(forms.slice(0, 2).map((line) => line.split(':')[0])).toEqual([
      '  - restatingDocComment',
      '  - longDocComment',
    ]);
  });

  it('lists the rules of the project around the current folder when none is given', () => {
    const root = makeTemporaryRoot('nitpicker-reference-cwd-');
    writeFileSync(path.join(root, 'nitpicker.config.json'), '{"preset":"java"}');
    const cwd = vi.spyOn(process, 'cwd').mockReturnValue(root);
    const output = captureOutput();

    try {
      const exitCode = runCli({
        arguments_: ['rules'],
        environment: {},
        stdout: output.stdout,
        stderr: output.stderr,
      });

      expect(exitCode).toBe(0);
      expect(listedIds(output.stdoutText)).toEqual(idsReportedBy('java'));
    } finally {
      cwd.mockRestore();
    }
  });
});
