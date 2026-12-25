import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { isInsideDirectory, realPath } from '../../../../../shared/paths/contained-path.mts';
import { allowedForm, messageFields } from '../../../../../shared/policy.mts';
import { exceptionHint } from '../../../../../shared/rules/exceptions.mts';
import { lastOf } from '../../../../../shared/lists/lists.mts';
import {
  fieldOf,
  listOf,
  parseJson,
  textOf,
  textsOf,
} from '../../../../../shared/values/readers.mts';
import type { JavaFinding } from '../../../adapters/typed/java-values.mts';
import {
  TEST_ONLY_TOOL,
  UNREAD_PARAMETER_RULE,
  UNUSED_METHOD_RULE,
} from '../../../catalog/rules/review-rule-names.mts';
import { unnamedMethods } from '../../../adapters/review-rules/unused-method/named-methods.mts';
import { STATED_RULE_IDS } from '../../../../../shared/project-rules/families/stated-rules.mts';

const UNUSED_METHOD = `${TEST_ONLY_TOOL}/${UNUSED_METHOD_RULE}`;
const MESSAGES: ReadonlyMap<string, string> = new Map([
  [
    `structure/${STATED_RULE_IDS.unreadSetting}`,
    'The setting {key} is bound to {symbol}, and nothing in the build reads it, so changing it does nothing. ' +
      allowedForm('Use it where it was meant to apply, or delete it.'),
  ],
  [
    UNUSED_METHOD,
    'Method {symbol} is not used: {callers}. ' +
      allowedForm('Delete it, with any test of it.') +
      ' Code outside this build is not seen.',
  ],
  [
    `${TEST_ONLY_TOOL}/${UNREAD_PARAMETER_RULE}`,
    'No implementation of `{method}` reads `{parameter}` ({implementations} checked). ' +
      allowedForm('Remove it from the interface, the implementations and the callers.'),
  ],
]);

const ONLY_TESTS = 'only tests call it';
const NESTED = /[.$]/u;
const PARAMETERS = /\(.*$/u;

type Place = { readonly projectRoot: string; readonly report: string };

function valuesOf(row: unknown): Record<string, string> | undefined {
  const values = fieldOf(row, 'values');
  return typeof values === 'object' && values !== null
    ? Object.fromEntries(Object.entries(values).map(([name, value]) => [name, textOf(value)]))
    : undefined;
}

function fileOf(row: unknown, projectRoot: string): string {
  const source = realPath(textOf(fieldOf(row, 'source')));
  return path.relative(realPath(projectRoot), source).replaceAll('\\', '/');
}

function circlesOf(row: unknown): unknown[] {
  return [fieldOf(row, 'circle')].filter((circle) => circle !== undefined);
}

function withoutNamedMethods(
  rows: readonly unknown[],
  { projectRoot, judged }: { readonly projectRoot: string; readonly judged: ReadonlySet<string> },
): unknown[] {
  const { true: methods = [], false: others = [] } = Object.groupBy(rows, (row) =>
    String(textOf(fieldOf(row, 'rule')) === UNUSED_METHOD),
  );
  const unused = methods.map((row) => {
    const [owner = '', method = ''] = textOf(fieldOf(row, 'symbol')).split('#');
    return {
      row,
      owner: lastOf(owner.split(NESTED), owner),
      method: method.replace(PARAMETERS, ''),
      file: fileOf(row, projectRoot),
      isTested: valuesOf(row)?.['callers'] === ONLY_TESTS,
    };
  });
  const unnamed = new Set(unnamedMethods(projectRoot, unused, judged).map(({ row }) => row));
  const entered = new Set(methods.filter((row) => !unnamed.has(row)).flatMap(circlesOf));
  function isLeft(row: unknown): boolean {
    return unnamed.has(row) && !circlesOf(row).some((circle) => entered.has(circle));
  }
  return [...others, ...methods.filter(isLeft)];
}

function findingOf(row: unknown, projectRoot: string): JavaFinding[] {
  const id = textOf(fieldOf(row, 'rule'));
  const message = MESSAGES.get(id);
  const values = valuesOf(row);
  if (message === undefined || values === undefined) {
    return [];
  }
  const [tool = '', rule = ''] = id.split('/');
  const symbol = textOf(fieldOf(row, 'symbol'));
  const file = fileOf(row, projectRoot);
  return [
    {
      tool,
      rule,
      path: file,
      identity: `symbol:${symbol}`,
      symbol,
      location: { line: Number(fieldOf(row, 'line')) },
      ...messageFields(`${message} ${exceptionHint(id, file)}`, { ...values, symbol }),
      classification: 'descriptive',
    },
  ];
}

export function buildIndexFindings({ projectRoot, report }: Place): JavaFinding[] {
  if (!existsSync(report)) {
    return [];
  }
  const root = realPath(projectRoot);
  const written = parseJson(readFileSync(report, 'utf8'));
  const rows = listOf(fieldOf(written, 'findings')).filter((row) =>
    isInsideDirectory(root, realPath(textOf(fieldOf(row, 'source')))),
  );
  const judged = new Set(
    textsOf(fieldOf(written, 'sources')).map((source) =>
      path.join(projectRoot, path.relative(root, realPath(source))),
    ),
  );
  return withoutNamedMethods(rows, { projectRoot, judged }).flatMap((row) =>
    findingOf(row, projectRoot),
  );
}
