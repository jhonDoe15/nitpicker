import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { realPath } from '../../../../../shared/paths/contained-path.mts';
import { allowedForm, messageFields } from '../../../../../shared/policy.mts';
import { exceptionHint } from '../../../../../shared/rules/exceptions.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';
import type { JavaFinding } from '../../../adapters/typed/java-values.mts';
import { STATED_RULE_IDS } from '../../../../../shared/project-rules/families/stated-rules.mts';

const MESSAGES: ReadonlyMap<string, string> = new Map([
  [
    `structure/${STATED_RULE_IDS.unreadSetting}`,
    'The setting {key} is bound to {symbol}, and nothing in the build reads it, so changing it does nothing. ' +
      allowedForm('Use it where it was meant to apply, or delete it.'),
  ],
]);

type Place = { readonly projectRoot: string; readonly report: string };

function valuesOf(row: unknown): Record<string, string> | undefined {
  const values = fieldOf(row, 'values');
  return typeof values === 'object' && values !== null
    ? Object.fromEntries(Object.entries(values).map(([name, value]) => [name, textOf(value)]))
    : undefined;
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
  const source = realPath(textOf(fieldOf(row, 'source')));
  const file = path.relative(realPath(projectRoot), source).replaceAll('\\', '/');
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
  return listOf(fieldOf(parseJson(readFileSync(report, 'utf8')), 'findings')).flatMap((row) =>
    findingOf(row, projectRoot),
  );
}
