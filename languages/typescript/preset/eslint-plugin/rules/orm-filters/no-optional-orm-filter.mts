import type TypeScript from 'typescript';
import {
  typedProgramRule,
  type ProgramFinding,
  type ProgramScope,
} from '../program-rules/typed-program-rule.mts';
import { isOwnerField } from '../record-scope/query-sites.mts';
import { ts } from '../typed/typescript-views.mts';
import { filterSites, type FilterSite, type Reach } from './filter-sites.mts';
import { filterValues, type FilterValue } from './values/filter-values.mts';
import { droppingClient } from './orm-clients.mts';
import { isGuarded } from './values/value-guards.mts';
import { includesUndefined, originOf } from './values/value-origins.mts';

const MESSAGE = [
  '`{{value}}` can be `undefined` here. {{client}} then leaves the `{{key}}` condition out, and `{{method}}`',
  '{{effect}}. Check the value first and stop when it is missing, so the query always has its condition.',
].join(' ');
const EFFECTS: Readonly<Record<Reach, string>> = {
  write: 'changes or deletes rows it should leave alone',
  record: 'returns a record that belongs to something else',
  list: 'answers from every row, not only the matching ones',
};
const KEYED = /(?:^|_)id$|Id$|^email$/u;
const MAX_VALUE = 60;

function matters(
  { key, value }: FilterValue,
  {
    reach,
    alone,
    scope,
  }: { readonly reach: Reach; readonly alone: boolean; readonly scope: ProgramScope },
): boolean {
  const { kind, identity } = originOf(value, scope);
  if (kind === 'chosen') {
    return false;
  }
  if (reach === 'list') {
    return kind === 'local' && (isOwnerField(key) || (identity && KEYED.test(key)));
  }
  return kind === 'local' || (alone && !identity);
}

function shown(value: TypeScript.Expression, sourceFile: TypeScript.SourceFile): string {
  const text = value.getText(sourceFile).replaceAll(/\s+/gu, ' ');
  const characters = Array.from(text);
  return characters.length > MAX_VALUE ? `${characters.slice(0, MAX_VALUE).join('')}...` : text;
}

function findingsAt(site: FilterSite, scope: ProgramScope): ProgramFinding[] {
  const { values, whole } = filterValues(site.filter, scope);
  const optional = values.filter(
    ({ value }) =>
      !ts.isElementAccessExpression(value) &&
      includesUndefined(scope.checker.getTypeAtLocation(value)),
  );
  const client = optional.length === 0 ? undefined : droppingClient(site, scope);
  if (client === undefined) {
    return [];
  }
  const alone = whole && values.length === 1;
  return optional
    .filter(
      (each) =>
        matters(each, { reach: site.reach, alone, scope }) &&
        !isGuarded({ value: each, query: site.call, scope }),
    )
    .map(({ key, value }) => ({
      node: value,
      data: {
        value: shown(value, scope.sourceFile),
        client,
        key,
        method: site.method,
        effect: EFFECTS[site.reach],
      },
    }));
}

function once(findings: readonly ProgramFinding[]): ProgramFinding[] {
  return [...new Map(findings.map((finding) => [finding.node, finding])).values()];
}

export const rule = typedProgramRule({
  description:
    'Give an ORM filter a value that cannot be undefined, so its condition is never dropped',
  messageId: 'optional',
  messages: { optional: MESSAGE },
  findings: (scope) =>
    once(filterSites(scope.sourceFile).flatMap((site) => findingsAt(site, scope))),
});
