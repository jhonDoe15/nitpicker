import type { TSESTree } from '@typescript-eslint/utils';
import {
  columnKey,
  isOwnedBy,
  isValue,
  LISTED,
  NULL,
  ownColumn,
  SET,
  VALUE,
  valueTexts,
  type Fact,
  type Tables,
} from './column-facts.mts';

type Parts = { readonly facts: readonly Fact[]; readonly isWhole: boolean };
type Sql = { readonly tables: Tables; readonly expressions: readonly TSESTree.Node[] };
type Compared = { readonly list: string | undefined; readonly value: string | undefined };

const NAMED_TEXT = /^\s*(?:(?<owner>\w+)\.)?(?<name>\w+)\s*=\s*(?::\w+|\?|\$\d+|'[^']*'|\d+)\s*$/u;
const OR_TEXT = /\bor\b/iu;
const AND_TEXT = /\band\b/iu;
const IN_BRACKETS = /^\s*\((?<inner>[^()]*)\)\s*$/u;
const SQL_PART =
  /^(?<column>\{\d+\}|"?\w+"?)(?:\s*=(?<value>[^=].*)|\s+(?:is\s+(?<negated>not\s+)?(?<empty>null)|in\s*\((?<list>[^()]*)\)))?$/isu;
const SQL_VALUE =
  /^\s*(?:'(?<text>[^']*)'|(?<plain>true|false|\d+)|\{(?<index>\d+)\})(?:::\w+)?\s*$/iu;
const EXPRESSION = /^\{(?<index>\d+)\}$/u;

export function textFacts({ wanted }: Tables, text: string): Fact[] {
  if (OR_TEXT.test(text)) {
    return [];
  }
  return text.split(AND_TEXT).flatMap((part): Fact[] => {
    const found = NAMED_TEXT.exec(part)?.groups;
    return found?.['name'] !== undefined && isOwnedBy(found['owner'], wanted)
      ? [{ column: columnKey(found['name']), kind: VALUE, texts: [] }]
      : [];
  });
}

function columnIn({ tables, expressions }: Sql, text: string): string | undefined {
  const index = EXPRESSION.exec(text)?.groups?.['index'];
  return index === undefined
    ? columnKey(text.replaceAll('"', ''))
    : ownColumn(tables, expressions[Number(index)]);
}

function textsOf({ tables, expressions }: Sql, text: string): readonly string[] | undefined {
  const found = SQL_VALUE.exec(text)?.groups;
  if (found === undefined) {
    return undefined;
  }
  const expression = expressions[Number(found['index'])];
  if (expression === undefined) {
    return [found['text'] ?? String(found['plain']).toLowerCase()];
  }
  return isValue(tables, expression) ? valueTexts(tables, expression) : undefined;
}

function listTexts(sql: Sql, list: string): readonly string[] | undefined {
  const items = list.split(',').map((item) => textsOf(sql, item));
  const texts = items.filter((item) => item !== undefined);
  return texts.length < items.length ? undefined : texts.flat();
}

function comparedFact(sql: Sql, column: string, { list, value }: Compared): Fact | undefined {
  const texts = list === undefined ? textsOf(sql, value ?? 'true') : listTexts(sql, list);
  return texts && { column, kind: list === undefined ? VALUE : LISTED, texts };
}

function partFact(sql: Sql, part: string): Fact | undefined {
  const { column: written, empty, negated, list, value } = SQL_PART.exec(part.trim())?.groups ?? {};
  const column = written === undefined ? undefined : columnIn(sql, written);
  if (column === undefined) {
    return undefined;
  }
  return empty === undefined
    ? comparedFact(sql, column, { list, value })
    : { column, kind: negated === undefined ? NULL : SET, texts: [] };
}

export function sqlFacts(tables: Tables, { quasis, expressions }: TSESTree.TemplateLiteral): Parts {
  const written = quasis
    .map(({ value }) => String(value.cooked))
    .reduce((text, next, index) => `${text}{${String(index - 1)}}${next}`);
  const text = IN_BRACKETS.exec(written)?.groups?.['inner'] ?? written;
  if (OR_TEXT.test(text)) {
    return { facts: [], isWhole: false };
  }
  const read = text.split(AND_TEXT).map((part) => partFact({ tables, expressions }, part));
  const facts = read.filter((fact) => fact !== undefined);
  return { facts, isWhole: facts.length === read.length };
}
