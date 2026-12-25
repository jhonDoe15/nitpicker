import type { TSESTree } from '@typescript-eslint/utils';
import {
  columnKey,
  isOwnedBy,
  isValue,
  ONE_OF,
  NULL,
  ownColumn,
  NOT_NULL,
  VALUE,
  valueTexts,
  type Fact,
  type Tables,
} from './column-facts.mts';

type Parts = { readonly facts: readonly Fact[]; readonly isWhole: boolean };
type Sql = { readonly tables: Tables; readonly expressions: readonly TSESTree.Node[] };
type Compared = { readonly list: string | undefined; readonly value: string | undefined };

const NAMED_TEXT = /^\s*(?:(?<owner>\w+)\.)?(?<name>\w+)\s*=\s*(?::\w+|\?|\$\d+|'[^']*'|\d+)\s*$/u;
const UNCLEAR_TEXT = /\b(?:case|or)\b/iu;
const WORD_OR_BRACKET = /'[^']*'|[()]|\b(?:and|between)\b/giu;
const AND_LENGTH = 3;
const IN_BRACKETS = /^\s*\((?<inner>[^()]*)\)\s*$/u;
const SQL_PART = /^(?<column>\{\d+\}|"?\w+"?)(?<test>\W.*)?$/su;
const SQL_TEST =
  /^(?:=(?<value>[^=].*)|is\s+(?<negated>not\s+)?(?<empty>null)|in\s*\((?<list>[^()]*)\))$/isu;
const SQL_VALUE =
  /^\s*(?:'(?<text>[^']*)'|(?<plain>true|false|\d+)|\{(?<index>\d+)\})(?:::\w+)?\s*$/iu;
const EXPRESSION = /^\{(?<index>\d+)\}$/u;

type Split = {
  readonly depth: number;
  readonly isRange: boolean;
  readonly ends: readonly number[];
};

function afterToken(split: Split, token: string, index: number): Split {
  const { depth, isRange, ends } = split;
  if (token === '(' || token === ')') {
    return { ...split, depth: depth + (token === '(' ? 1 : -1) };
  }
  if (depth !== 0 || token.startsWith("'")) {
    return split;
  }
  const isBetween = token.toLowerCase() === 'between';
  return { depth, isRange: isBetween, ends: isBetween || isRange ? ends : [...ends, index] };
}

function conditionTexts(text: string): string[] {
  let split: Split = { depth: 0, isRange: false, ends: [] };
  for (const found of text.matchAll(WORD_OR_BRACKET)) {
    split = afterToken(split, found[0], found.index);
  }
  const starts = [0, ...split.ends.map((end) => end + AND_LENGTH)];
  return starts.map((start, index) => text.slice(start, split.ends[index]));
}

export function textFacts({ wanted }: Tables, text: string): Fact[] {
  if (UNCLEAR_TEXT.test(text)) {
    return [];
  }
  return conditionTexts(text).flatMap((part): Fact[] => {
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
  const isList = list !== undefined;
  const texts = isList ? listTexts(sql, list) : textsOf(sql, value ?? '');
  return texts && { column, kind: isList ? ONE_OF : VALUE, texts };
}

function testedFact(sql: Sql, column: string, test: string): Fact | undefined {
  const { empty, negated, list, value } = SQL_TEST.exec(test)?.groups ?? {};
  return empty === undefined
    ? comparedFact(sql, column, { list, value })
    : { column, kind: negated === undefined ? NULL : NOT_NULL, texts: [] };
}

function partFact(sql: Sql, part: string): Fact | undefined {
  const found = SQL_PART.exec(part.trim())?.groups;
  const written = found?.['column'];
  const column = written === undefined ? undefined : columnIn(sql, written);
  return column === undefined
    ? undefined
    : testedFact(sql, column, (found?.['test'] ?? '= true').trim());
}

export function sqlFacts(tables: Tables, { quasis, expressions }: TSESTree.TemplateLiteral): Parts {
  const written = quasis
    .map(({ value }) => String(value.cooked))
    .reduce((text, next, index) => `${text}{${String(index - 1)}}${next}`);
  const text = IN_BRACKETS.exec(written)?.groups?.['inner'] ?? written;
  if (UNCLEAR_TEXT.test(text)) {
    return { facts: [], isWhole: false };
  }
  const read = conditionTexts(text).map((part) => partFact({ tables, expressions }, part));
  const facts = read.filter((fact) => fact !== undefined);
  return { facts, isWhole: facts.length === read.length };
}
