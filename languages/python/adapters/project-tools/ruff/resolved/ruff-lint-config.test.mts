import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import type { SpawnFunction } from '../../../execution/typed/process-types.mts';
import { createScratch } from '../../../test-support/scratch.mts';
import { createToolContext } from '../../../test-support/typed/tool-context.mts';
import { parseToml } from '../../layers/project-tool-layers.mts';
import { optionsOverNitpickerRules, ruffLintConfig } from '../ruff-lint-config.mts';

const scratch = createScratch();

afterEach(scratch.cleanup);

const NITPICKER = [
  'line-length = 88',
  '[lint]',
  'select = ["E501"]',
  'ignore = ["T20"]',
  '[lint.flake8-quotes]',
  'inline-quotes = "double"',
  '',
].join('\n');

const PROJECT = [
  'line-length = 100',
  'target-version = "py39"',
  'extend-exclude = ["gen"]',
  '[lint]',
  'exclude = ["legacy"]',
  '[lint.flake8-quotes]',
  'inline-quotes = "single"',
  '',
].join('\n');

const codes = (entries: readonly string[]) => entries.map((code) => `\trule (${code}),`).join('\n');

const ignore = (pattern: string, ignored: readonly string[]) =>
  `absolute_matcher = "/x/${pattern}"\nbasename_matcher = "${pattern}"\nnegated = false\ndata = [\n${codes(ignored)}\n]`;

function settings(enabled: readonly string[], ignores: readonly string[] = []): string {
  return `\nlinter.rules.enabled = [\n${codes(enabled)}\n]\nlinter.per_file_ignores = {\n${ignores.join('\n')}\n}\n`;
}

const spawn: SpawnFunction = (_command, args) => {
  const own = args.some((argument) => argument.endsWith('nitpicker-ruff.toml'));
  const ignores = [
    ignore('t_*.py', ['F401', 'E501']),
    ignore('t_*.py', ['T201']),
    ignore('own.py', ['E501']),
  ];
  return {
    status: 0,
    stdout: own ? settings(['E501']) : settings(['T201', 'F401', 'E501'], ignores),
    stderr: '',
  };
};

type Options = {
  precedence?: string[];
  conventions?: Readonly<Record<string, string>>;
  tools?: SpawnFunction;
};

function lint(
  files: Readonly<Record<string, string>>,
  { precedence, conventions, tools = spawn }: Options = {},
) {
  const projectRoot = scratch.write(scratch.directory(), { '.git/HEAD': '', ...files });
  const reportRoot = scratch.directory();
  writeFileSync(path.join(reportRoot, 'nitpicker-ruff-preview.json'), '[]');
  writeFileSync(path.join(reportRoot, 'nitpicker-ruff.toml'), NITPICKER);
  const context = createToolContext({
    projectRoot,
    liveRoot: projectRoot,
    reportRoot,
    spawn: tools,
    ...(conventions === undefined ? {} : { conventions }),
    ...(precedence === undefined ? {} : { toolPrecedence: { ruff: precedence } }),
  });
  return { reportRoot, result: () => ruffLintConfig(context) };
}

const written = (file: string) => parseToml(readFileSync(file, 'utf8'));

describe('the ruff config nitpicker lints with', () => {
  it('is the nitpicker one without the opt-in, at the followed line length', () => {
    const { reportRoot, result } = lint(
      { 'ruff.toml': PROJECT },
      { conventions: { 'python.lineLength': '79' } },
    );

    expect(result()).toEqual({
      file: path.join(reportRoot, 'nitpicker-ruff.toml'),
      setsTargetVersion: false,
      lineLength: '79',
    });
  });

  it.each([
    [undefined, '100'],
    [{ 'python.lineLength': '100' }, '100'],
    [{ 'python.lineLength': '79' }, '79'],
  ])('layers the project first, with conventions %j at %s columns', (conventions, lineLength) => {
    const { reportRoot, result } = lint(
      { 'ruff.toml': PROJECT },
      { precedence: ['project', 'nitpicker'], ...(conventions ? { conventions } : {}) },
    );
    const file = path.join(reportRoot, 'nitpicker-ruff-layered.toml');

    expect(result()).toEqual({ file, setsTargetVersion: true, lineLength });
    expect(written(file)).toEqual({
      'line-length': 100,
      'target-version': 'py39',
      'extend-exclude': ['gen'],
      lint: {
        'flake8-quotes': { 'inline-quotes': 'single' },
        select: ['E501', 'F401', 'T201'],
        'per-file-ignores': { 't_*.py': ['F401', 'T201'] },
        exclude: ['legacy'],
      },
    });
  });

  it('keeps the nitpicker options and ignores when nitpicker is listed first', () => {
    const { reportRoot, result } = lint(
      { 'ruff.toml': PROJECT },
      { precedence: ['nitpicker', 'project'] },
    );
    const file = path.join(reportRoot, 'nitpicker-ruff-layered.toml');

    expect(result()).toEqual({ file, setsTargetVersion: false, lineLength: '88' });
    expect(written(file)).toEqual({
      'extend-exclude': ['gen'],
      lint: {
        'flake8-quotes': { 'inline-quotes': 'double' },
        select: ['E501', 'F401'],
        'per-file-ignores': { 't_*.py': ['F401'] },
        exclude: ['legacy'],
      },
    });
  });

  it('writes no exclusions or per-file ignores when there are none', () => {
    const { reportRoot, result } = lint(
      { 'ruff.toml': '[lint]\n' },
      {
        precedence: ['project'],
        tools: () => ({ status: 0, stdout: settings(['E501']), stderr: '' }),
      },
    );
    const file = path.join(reportRoot, 'nitpicker-ruff-layered.toml');

    expect(result()).toEqual({ file, setsTargetVersion: false, lineLength: '88' });
    expect(written(file)).toEqual({
      lint: { 'flake8-quotes': { 'inline-quotes': 'double' }, select: ['E501'] },
    });
  });

  it.each([
    [
      'is missing',
      {},
      /^"tools\.ruff\.precedence" lists "project" but a ruff config .+ is missing/u,
    ],
    [
      'does not parse',
      { 'ruff.toml': 'line-length = \n' },
      /^The ruff config .+ruff\.toml could not be parsed \(/u,
    ],
  ])('fails when the listed project config %s', (_, files, message) => {
    expect(lint(files, { precedence: ['project'] }).result).toThrow(message);
  });
});

describe('the project options that reach the rules of nitpicker', () => {
  const root = (files: Readonly<Record<string, string>>) =>
    scratch.write(scratch.directory(), { '.git/HEAD': '', ...files });

  it('are named from the project ruff config', () => {
    const project = root({ 'ruff.toml': '[lint]\ndummy-variable-rgx = "_"\n' });

    expect(optionsOverNitpickerRules(project)).toEqual(['dummy-variable-rgx']);
  });

  it('are none without a ruff config', () => {
    expect(optionsOverNitpickerRules(root({}))).toEqual([]);
  });
});
