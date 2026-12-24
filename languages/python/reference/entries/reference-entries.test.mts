import { describe, expect, it } from 'vitest';
import { allowedOf, describedBy } from '../hint-text.mts';
import { ruffEntries } from '../ruff-entries.mts';
import { pythonRulesEntries } from '../rules-entries.mts';
import { pythonToolEntries } from '../tool-entries.mts';
import type { RuffRule } from '../typed/ruff-rule-views.mts';

const rule = (extra: Partial<RuffRule>): RuffRule => ({
  code: 'F999',
  name: 'demo-rule',
  linter: 'Pyflakes',
  summary: 'Unused {name} in {scope}',
  ...extra,
});

const common = {
  id: 'ruff/F999',
  tool: 'ruff',
  rule: 'F999',
  anchor: 'ruff-f999',
  page: 'python-ruff',
  analyzers: { python: ['python'] },
  links: [
    { label: 'Ruff rule documentation', url: 'https://docs.astral.sh/ruff/rules/demo-rule/' },
  ],
  exception: { key: 'python.exceptions', rule: 'F999' },
};

const SELECTED =
  'Selected in the ruff config of the Python preset, with the Pyflakes rules (`demo-rule`).';

describe('hint text', () => {
  it('reads a fixed text, or asks a function for the placeholder subject', () => {
    expect([
      allowedOf({ tool: 'ruff', allowed: 'Do this.' }),
      allowedOf({ tool: 'ruff', allowed: (subject) => `Remove ${subject}.` }),
      allowedOf({ tool: 'ruff' }),
    ]).toEqual(['Do this.', 'Remove <name>.', undefined]);
  });

  it('describes with the reference data of the hint, or with none', () => {
    const describe = (subject: string, _libraries: unknown, data: object) =>
      `${subject} ${JSON.stringify(data)}`;

    expect([
      describedBy({ tool: 'ruff', describe, referenceData: { limit: 3 } }),
      describedBy({ tool: 'ruff', describe }),
      describedBy({ tool: 'ruff' }),
    ]).toEqual(['<name> {"limit":3}', '<name> {}', undefined]);
  });
});

describe('ruff entries', () => {
  it('uses the summary with its placeholders bracketed when ruff explains nothing', () => {
    expect(ruffEntries({ version: '1', rules: [rule({})] })).toEqual([
      { ...common, summary: 'Unused <name> in <scope>', why: SELECTED },
    ]);
  });

  it('prefers the explanation of ruff and shows its example and safe fix', () => {
    const rules = [
      rule({ whatItDoes: 'Finds it.', why: 'It hurts.', useInstead: 'x = 1', safeFix: true }),
    ];

    expect(ruffEntries({ version: '1', rules })).toEqual([
      {
        ...common,
        summary: 'Finds it.',
        why: `It hurts. ${SELECTED}`,
        example: { code: 'x = 1', language: 'python' },
        fixableIn: ['python'],
      },
    ]);
  });

  it('leaves out the rules the preset does not select', () => {
    expect(ruffEntries({ version: '1', rules: [rule({ code: 'ZZZ999' })] })).toEqual([]);
  });

  it('reads the recorded snapshot by default and takes the allowed form from a hint', () => {
    const entry = ruffEntries().find(({ rule: code }) => code === 'ARG001');

    expect([entry?.id, entry?.allowed]).toEqual([
      'ruff/ARG001',
      'Remove the unused argument and update the callers. One that a signature requires (a callback, a hook) starts with an underscore, `_context`; a method that overrides a base class takes `@typing.override` (`typing_extensions.override` before Python 3.12) instead; a parameter that a framework passes by keyword keeps its name, and that path gets an exception.',
    ]);
  });
});

describe('python rules entries', () => {
  const routeOf = (name: string) =>
    pythonRulesEntries().find(({ rule: id }) => id === name)?.exception;

  it('sends a rule to the top-level exceptions only when its hint says so', () => {
    expect([routeOf('unused-option'), routeOf('simpler-boolean-logic')]).toEqual([
      { key: 'exceptions', rule: 'unused-option' },
      { key: 'python.exceptions', rule: 'simpler-boolean-logic' },
    ]);
  });
});

describe('type checker and tool entries', () => {
  const entryOf = (id: string) => pythonToolEntries().find((entry) => entry.id === id);

  it('names a family for each checker, bare where the checker prints its own names', () => {
    expect(
      ['mypy/<error code>', 'pyright/<rule>', 'basedpyright/<rule>'].map((id) => [
        entryOf(id)?.samples,
        entryOf(id)?.barePattern,
      ]),
    ).toEqual([
      [['mypy/arg-type'], undefined],
      [['pyright/reportOptionalMemberAccess'], true],
      [['basedpyright/reportAny'], true],
    ]);
  });

  it('gives a hinted diagnostic an exception route unless its hint forbids one', () => {
    expect([
      entryOf('mypy/unused-ignore')?.exception,
      entryOf('mypy/import-untyped')?.exception,
    ]).toEqual([
      { note: 'It has no exception route.' },
      { key: 'python.exceptions', rule: 'import-untyped' },
    ]);
  });

  it('keeps the own analyzers and exception note of a row, or the Python defaults', () => {
    expect(
      ['mutmut/mutant-ignored', 'import-linter/contract-broken'].map((id) => [
        entryOf(id)?.analyzers,
        entryOf(id)?.exception,
      ]),
    ).toEqual([
      [
        { python: ['mutation'] },
        { note: 'Ignore comments and patterns are not an exception route.' },
      ],
      [{ python: ['python'] }, { key: 'python.exceptions', rule: 'contract-broken' }],
    ]);
  });
});
