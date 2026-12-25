import type { TSESTree } from '@typescript-eslint/utils';
import {
  columnKey,
  isOwnedBy,
  isValue,
  ONE_OF,
  NULL,
  ownColumn,
  NONE_OF,
  NOT_NULL,
  VALUE,
  valueTexts,
  type Fact,
  type Tables,
} from './column-facts.mts';

type Parts = { readonly facts: readonly Fact[]; readonly isWhole: boolean };
type Sql = { readonly tables: Tables; readonly expressions: readonly TSESTree.Node[] };

const NAMED_TEXT = /^\s*(?:(?<owner>\w+)\.)?(?<name>\w+)\s*=\s*(?::\w+|\?|\$\d+|'[^']*'|\d+)\s*$/u;
const UNCLEAR_TEXT = /\b(?:case|or)\b/iu;
const WORD_OR_BRACKET = /'[^']*'|[()]|\b(?:and|between)\b/giu;
const AND_LENGTH = 3;
const IN_BRACKETS = /^\s*\((?<inner>[^()]*)\)\s*$/u;
const SQL_PART = /^(?<column>\{\d+\}|"?\w+"?)(?<test>\W.*)?$/su;
const SQL_TEST = /^(?<operator>=|<>|!=|is\s+(?:not\s+)?null\b|(?:not\s+)?in\b)(?<operand>.*)$/isu;
const SPACES = /\s+/gu;
const SQL_KINDS = new Map<string, Fact['kind']>([
  ['=', VALUE],
  ['<>', NONE_OF],
  ['!=', NONE_OF],
  ['in', ONE_OF],
  ['not in', NONE_OF],
  ['is null', NULL],
  ['is not null', NOT_NULL],
]);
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

function operandTexts(sql: Sql, operator: string, operand: string): readonly string[] | undefined {
  if (operator.startsWith('is')) {
    return operand === '' ? [] : undefined;
  }
  if (!operator.endsWith('in')) {
    return textsOf(sql, operand);
  }
  const list = IN_BRACKETS.exec(operand)?.groups?.['inner'];
  return list === undefined ? undefined : listTexts(sql, list);
}

function testedFact(sql: Sql, column: string, test: string): Fact | undefined {
  const { operator, operand } = SQL_TEST.exec(test)?.groups ?? {};
  const word = operator?.toLowerCase().replaceAll(SPACES, ' ') ?? '';
  const kind = SQL_KINDS.get(word);
  const texts = operandTexts(sql, word, operand ?? '');
  return kind && texts && { column, kind, texts };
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
