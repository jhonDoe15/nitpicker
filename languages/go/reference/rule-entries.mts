import { readFileSync } from 'node:fs';
import { counterpartsOf } from '../../../shared/reference/counterparts.mts';
import { asSentence, ruleEntry } from '../../../shared/reference/entry.mts';
import type { ExceptionRoute, RuleEntry } from '../../../shared/reference/typed/entry-types.mts';
import { fieldsOf, parseJson, textOf } from '../../../shared/values/readers.mts';
import { lintHint, lintRule } from '../adapters/lint/lint-rules.mts';
import { isBroadGoRule } from '../catalog/go-broad-rules.mts';
import { GO_LINT_TOOLS } from '../catalog/go-config.mts';
import { GO_ANALYZER_NAME } from '../adapters/go-analyzer.mts';
import { OWN_SUMMARIES, testifylintSummary } from './own-summaries.mts';
import { ownRuleTable, type OwnRuleRow } from './own-rule-table.mts';

export type RuleListing = Readonly<Record<string, Readonly<Record<string, string>>>>;

type Listed = { readonly tool: string; readonly raw: string; readonly summary: string };

const LISTING = new URL('./lint-rules.json', import.meta.url);
const GUIDE = 'docs/go-preset.md';
const OWN_TOOL = 'go-rules';

const PAGE_OF_TOOL: Readonly<Record<string, string>> = {
  vet: 'go-vet',
  staticcheck: 'go-staticcheck',
  [OWN_TOOL]: 'go-nitpicker',
  build: 'go-nitpicker',
  race: 'go-nitpicker',
  gofmt: 'go-nitpicker',
  gofumpt: 'go-nitpicker',
  goimports: 'go-nitpicker',
};
const LINTER_PAGE = 'go-linters';
const BESIDE_THE_LINT_PROGRAM = [
  'deadcode/unreachable-func',
  'build/compile-error',
  'race/data-race',
  'gofmt/format',
  'gofumpt/format',
  'goimports/format',
];
const ALLOWED_BESIDE: Readonly<Record<string, string>> = {
  'deadcode/unreachable-func': 'Delete it, or call it.',
  'build/compile-error': 'Fix the compile error; nothing else is checked until it builds.',
  'race/data-race': 'Synchronise the access with a mutex, a channel or an atomic value.',
  'gofmt/format': 'Run `npx nitpicker --fix`.',
  'gofumpt/format': 'Run `npx nitpicker --fix`.',
  'goimports/format': 'Run `npx nitpicker --fix`.',
};

const WHY: Readonly<Record<string, string>> = {
  vet: '`go vet` and the extra `golang.org/x/tools` passes find code that compiles and does something else than it reads.',
  staticcheck:
    'staticcheck finds bugs, needless constructs and style slips that the compiler accepts.',
  errcheck: 'An error that is dropped hides a failure.',
  modernize: 'Newer Go has one shorter form for this; the older form is not kept beside it.',
  gosec: 'gosec finds constructs that open a security hole.',
  revive: 'revive settles forms that Go leaves open, so a project writes them one way.',
  gocritic: 'go-critic finds mistakes and needless forms the other linters do not look for.',
  [OWN_TOOL]: "nitpicker's own rule, for a form no bundled linter settles.",
  deadcode: 'A function that nothing reaches is code to read and maintain for no effect.',
  build: 'Code that does not compile cannot be run, tested or analysed.',
  race: 'A data race gives results that depend on timing, and the race detector saw this one happen.',
  gofmt: 'One layout for every file, so that reviews are about the code and not its formatting.',
  gofumpt: 'One layout for every file, so that reviews are about the code and not its formatting.',
  goimports:
    'One layout for every file, so that reviews are about the code and not its formatting.',
};
const CATALOG_WHY = 'The Go preset turns this linter on for a mistake `go vet` does not look for.';

const LINKS: Readonly<Record<string, (rule: string) => string>> = {
  staticcheck: (rule) => `https://staticcheck.dev/docs/checks/#${rule}`,
  gosec: () => 'https://github.com/securego/gosec#available-rules',
  revive: (rule) => `https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#${rule}`,
  gocritic: (rule) => `https://go-critic.com/overview#${rule.toLowerCase()}`,
  modernize: () => 'https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize',
};

export function lintListing(): RuleListing {
  const listing = fieldsOf(parseJson(readFileSync(LISTING, 'utf8')));
  return Object.fromEntries(
    Object.entries(listing).map(([tool, rules]) => [
      tool,
      Object.fromEntries(
        Object.entries(fieldsOf(rules)).map(([rule, summary]) => [rule, textOf(summary)]),
      ),
    ]),
  );
}

function listedRules(): Listed[] {
  const linted = Object.entries(lintListing()).flatMap(([tool, rules]) =>
    Object.entries(rules).map(([raw, summary]) => ({ tool, raw, summary })),
  );
  const others = BESIDE_THE_LINT_PROGRAM.map((id) => {
    const [tool = '', raw = ''] = id.split('/');
    return { tool, raw, summary: '' };
  });
  return [...linted, ...others];
}

function summaryOf({ tool, raw, summary }: Listed, rule: string): string {
  const own = OWN_SUMMARIES[`${tool}/${rule}`];
  const fallback = tool === 'testifylint' ? testifylintSummary(raw) : summary;
  return asSentence(own ?? fallback);
}

function detailsOf(
  { tool, raw }: Listed,
  rule: string,
  rows: ReadonlyMap<string, OwnRuleRow>,
): { readonly allowed?: string; readonly scope?: string } {
  const row = tool === OWN_TOOL ? rows.get(rule) : undefined;
  if (row !== undefined) {
    return { allowed: asSentence(row.allowed), scope: asSentence(row.reports) };
  }
  const allowed = ALLOWED_BESIDE[`${tool}/${rule}`] ?? lintHint(tool, raw);
  return allowed === undefined ? {} : { allowed };
}

function exceptionOf(tool: string, rule: string): ExceptionRoute {
  return GO_LINT_TOOLS.includes(tool)
    ? { key: 'exceptions', rule: `${tool}/${rule}` }
    : { note: 'It has no exception.' };
}

function goEntry(listed: Listed, rows: ReadonlyMap<string, OwnRuleRow>): RuleEntry {
  const { tool, raw } = listed;
  const rule = lintRule(raw);
  const link = LINKS[tool]?.(rule);
  return ruleEntry({
    tool,
    rule,
    page: PAGE_OF_TOOL[tool] ?? LINTER_PAGE,
    analyzers: { go: [GO_ANALYZER_NAME] },
    summary: summaryOf(listed, rule),
    why: WHY[tool] ?? CATALOG_WHY,
    ...detailsOf(listed, rule, rows),
    ...(isBroadGoRule(tool, rule) ? { tier: 'broad' } : {}),
    exception: exceptionOf(tool, rule),
    docs: [{ label: 'Go preset guide', path: GUIDE }, ...counterpartsOf(`${tool}/${rule}`)],
    ...(link === undefined ? {} : { links: [{ label: `${tool} documentation`, url: link }] }),
  });
}

export function goRuleEntries(): RuleEntry[] {
  const rows = ownRuleTable();
  return listedRules().map((listed) => goEntry(listed, rows));
}
