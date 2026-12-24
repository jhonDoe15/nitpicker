import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';
import { createScratch } from '../adapters/test-support/scratch.mts';
import { pythonStyle as untypedStyle } from './python-style.mts';
import { pythonStyle } from './typed/convention-views.mts';

const scratch = createScratch();

afterEach(scratch.cleanup);

const summaryOf = (files: Record<string, string>, precedence: string[]) => {
  const projectRoot = scratch.write(scratch.directory(), files);
  const config = { python: { formatter: 'ruff' }, tools: { ruff: { precedence } } };
  return { projectRoot, lines: pythonStyle({ config, projectRoot }).summary({}) };
};

describe('the Python formatting summary', () => {
  it('prints the command the run uses', () => {
    const { lines } = summaryOf({ 'ruff.toml': 'line-length = 100\n' }, ['nitpicker']);

    expect(lines[0]).toBe(
      "Format with ruff: ruff format --isolated --target-version py38 --line-length 88 --config 'format.quote-style = \"double\"' --config 'indent-width = 4' .",
    );
  });

  it('names the ruff config the lint ignores when black formats, until ruff opts in', () => {
    const projectRoot = scratch.write(scratch.directory(), {
      'pyproject.toml': '[tool.black]\nline-length = 88\n\n[tool.ruff.lint]\nselect = ["D"]\n',
    });
    const linesWith = (tools: Exclude<NitpickerConfig['tools'], undefined>) =>
      pythonStyle({ config: { python: { formatter: 'black' }, tools }, projectRoot }).summary({});
    const notice =
      'Ignoring [tool.ruff] in pyproject.toml except lint.flake8-pytest-style; opt in with "tools": { "ruff": { "precedence": ["project", "nitpicker"] } }';

    expect(linesWith({})).toContain(notice);
    expect(linesWith({ ruff: { precedence: ['project'] } })).not.toContain(notice);
  });

  it('names the project options that replace the ones of nitpicker rules when it is first', () => {
    const files = {
      'ruff.toml': [
        '[lint]',
        'dummy-variable-rgx = ".*"',
        '',
        '[lint.pep8-naming]',
        'ignore-names = ["*"]',
        '',
        '[lint.pydocstyle]',
        'convention = "google"',
        '',
      ].join('\n'),
    };
    const lintLine = (precedence: string[]) =>
      summaryOf(files, precedence).lines.filter((line) => line.startsWith('ruff check: '));

    expect(lintLine(['project', 'nitpicker'])).toEqual([
      "ruff check: the project's dummy-variable-rgx, pep8-naming replace nitpicker's for its own rules",
    ]);
    expect(lintLine(['nitpicker', 'project'])).toEqual([]);
    expect(lintLine(['nitpicker'])).toEqual([]);
  });

  it('names the file when the project config does not parse', () => {
    const { projectRoot, lines } = summaryOf({ 'ruff.toml': 'line-length = \n' }, ['nitpicker']);

    expect(lines).toHaveLength(1);
    expect(lines[0]?.startsWith('Could not read the Python formatting settings: ')).toBe(true);
    expect(lines[0]?.includes(`${path.join(projectRoot, 'ruff.toml')} is not valid TOML`)).toBe(
      true,
    );
  });
});

const BLACK_PROJECT = {
  'pyproject.toml': '[tool.black]\nline-length = 100\nskip-string-normalization = true\n',
};

function styleOf(
  files: Record<string, string>,
  config: NitpickerConfig,
  source?: Record<string, string>,
) {
  const projectRoot = scratch.write(scratch.directory(), files);
  const texts = source && {
    paths: () => Object.keys(source),
    readMany: (names: readonly string[]) =>
      new Map(names.map((name) => [name, source[name] ?? ''])),
  };
  return untypedStyle({ config, projectRoot, source: texts });
}

describe('the Python style the project config sets', () => {
  const projectFirst = (formatter: string): NitpickerConfig => ({
    tools: { [formatter]: { precedence: ['project'] } },
  });

  it('reads black settings with its quote option as a quote style', () => {
    const { project } = styleOf(BLACK_PROJECT, {
      ...projectFirst('black'),
      python: { formatter: 'black' },
    });

    expect(project).toEqual({
      'python.lineLength': { choice: '100', from: 'your black config' },
      'python.quotes': { choice: 'single', from: 'your black config' },
    });
  });

  it('reads ruff settings as they are written', () => {
    const { project } = styleOf(
      { 'ruff.toml': '[format]\nquote-style = "single"\n' },
      projectFirst('ruff'),
    );

    expect(project).toEqual({ 'python.quotes': { choice: 'single', from: 'your ruff config' } });
  });

  it.each([
    ['black, single quotes', 'black', 'python.quotes', 'single', 'black accepts both quote styles'],
    ['black, double quotes', 'black', 'python.quotes', 'double', undefined],
    ['black, another setting', 'black', 'python.lineLength', 'single', undefined],
    ['ruff, single quotes', 'ruff', 'python.quotes', 'single', undefined],
  ])('notes %s', (_case, formatter, id, choice, note) => {
    expect(styleOf({}, { python: { formatter } }).note(id, choice)).toBe(note);
  });

  it('names what black has no setting for only while the head uses black too', () => {
    const headBlack = styleOf(BLACK_PROJECT, {}, BLACK_PROJECT);
    const movedFromBlack = styleOf({}, {}, BLACK_PROJECT);

    expect([headBlack.unused, movedFromBlack.unused]).toEqual([
      { 'python.indentation': 'black has no indentation setting' },
      {},
    ]);
  });

  it('names no ignored table for black without a [tool.black] table', () => {
    const lines = styleOf({ 'pyproject.toml': '[project]\n' }, { python: { formatter: 'black' } })
      .summary({})
      .filter((line) => line.startsWith('Ignoring'));

    expect(lines).toEqual([]);
  });
});
