import { commaParts } from './comma-parts.mts';
import type { ColumnName, SchemaChange, SchemaFacts } from '../schema-types.mts';

type Token = {
  readonly value: string;
  readonly word: string;
  readonly quoted: boolean;
  readonly at: number;
};

const PAREN: Readonly<Record<string, number>> = { '(': 1, ')': -1 };
const TOKEN =
  /\s+|--[^\n]*|\/\*[\s\S]*?\*\/|"(?:[^"]|"")*"|`[^`]*`|\[[^\]]*\]|'(?:[^']|'')*'|[\w$]+|[^\s\w$]/gu;
const SKIPPED = /^(?:\s|--|\/\*)/u;
const QUOTED = /^["`[]/u;
const TABLE_MODIFIERS = new Set([
  'or',
  'replace',
  'global',
  'local',
  'temporary',
  'temp',
  'unlogged',
]);
const UNIQUE = 'unique';
const INDEX_MODIFIERS = new Set([UNIQUE, 'concurrently']);
const OPTIONAL = new Set(['if', 'not', 'exists', 'only']);
const KEYED = new Set(['primary', UNIQUE, 'index', 'key']);
const NAME_TOKENS = 5;
const STATEMENT_VERBS = ['create', 'alter', 'drop'];
const DOLLAR_BODY = /\$(\w*)\$[\s\S]*?\$\1\$/gu;

const TABLE_WORD = 'table';

function tokensOf(text: string, offset: number): Token[] {
  return [...text.matchAll(TOKEN)]
    .filter(([value]) => !SKIPPED.test(value))
    .map((match) => {
      const [value] = match;
      const quoted = QUOTED.test(value);
      const plain = quoted ? value.slice(1, -1) : value;
      return { value: plain, word: plain.toLowerCase(), quoted, at: offset + match.index };
    });
}

function isWord(token: Token | undefined, word: string): boolean {
  return token !== undefined && !token.quoted && token.word === word;
}

function skipped(tokens: readonly Token[], start: number, words: ReadonlySet<string>): number {
  const found = tokens.slice(start).findIndex((token) => token.quoted || !words.has(token.word));
  return found < 0 ? tokens.length : start + found;
}

function nameAt(
  tokens: readonly Token[],
  start: number,
): { readonly name: string | undefined; readonly next: number } {
  let next = start;
  let name: Token | undefined;
  let done = false;
  for (const [offset, token] of tokens.slice(start, start + NAME_TOKENS).entries()) {
    if (!done && start + offset === next) {
      name = token;
      done = tokens[next + 1]?.value !== '.';
      next += done ? 1 : 2;
    }
  }
  return { name: name?.word, next: Math.max(next, start + 1) };
}

function closing(tokens: readonly Token[], open: number): number {
  let depth = 0;
  for (const [offset, token] of tokens.slice(open).entries()) {
    depth += PAREN[token.value] ?? 0;
    if (depth === 0) {
      return open + offset;
    }
  }
  return tokens.length;
}

function topLevelParts(tokens: readonly Token[]): Token[][] {
  return commaParts(tokens, {
    step: (token) => PAREN[token.value] ?? 0,
    isComma: (token) => token.value === ',',
  });
}

function columnList(tokens: readonly Token[], open: number): ColumnName[] {
  if (tokens[open]?.value !== '(') {
    return [];
  }
  return topLevelParts(tokens.slice(open + 1, closing(tokens, open))).map((part) =>
    part[1]?.value === '(' ? undefined : part[0]?.word,
  );
}

function afterConstraint(part: readonly Token[]): readonly Token[] {
  return isWord(part[0], 'constraint') ? part.slice(2) : part;
}

function keyedColumns(part: readonly Token[]): ColumnName[] {
  const open = part.findIndex((token) => token.value === '(');
  return open < 0 ? [] : columnList(part, open);
}

type Owner = { readonly table: string | undefined; readonly name: string | undefined };

function tableConstraint(
  { table, name }: Owner,
  part: readonly Token[],
  schema: SchemaFacts,
): boolean {
  const [first] = part;
  if (first === undefined) {
    return false;
  }
  if (isWord(first, 'foreign') && isWord(part[1], 'key')) {
    schema.foreignKeys.push({ table, columns: keyedColumns(part), at: first.at, name });
    return true;
  }
  if (!first.quoted && KEYED.has(first.word)) {
    schema.indexes.push({ table, columns: keyedColumns(part) });
    return true;
  }
  return !first.quoted && ['check', 'exclude', 'like'].includes(first.word);
}

function definitionFacts(
  table: string | undefined,
  rawPart: readonly Token[],
  schema: SchemaFacts,
): void {
  const part = afterConstraint(rawPart);
  const name = part === rawPart ? undefined : rawPart[1]?.word;
  const [first] = part;
  if (first === undefined || tableConstraint({ table, name }, part, schema)) {
    return;
  }
  const rest = part.slice(1);
  const reference = rest.find((token) => isWord(token, 'references'));
  if (reference !== undefined) {
    schema.foreignKeys.push({ table, columns: [first.word], at: reference.at, name });
  }
  if (rest.some((token) => isWord(token, 'primary') || isWord(token, UNIQUE))) {
    schema.indexes.push({ table, columns: [first.word] });
  }
}

function createTable(tokens: readonly Token[], start: number, schema: SchemaFacts): number {
  const { name, next } = nameAt(tokens, skipped(tokens, start, OPTIONAL));
  if (tokens[next]?.value !== '(') {
    return next;
  }
  const close = closing(tokens, next);
  for (const part of topLevelParts(tokens.slice(next + 1, close))) {
    definitionFacts(name, part, schema);
  }
  return close;
}

function actionFacts(
  table: string | undefined,
  action: readonly Token[],
  schema: SchemaFacts,
): void {
  if (!isWord(action[0], 'add')) {
    for (const change of alteration(table, action)) {
      schema.changes?.push(change);
    }
    return;
  }
  const body = action.slice(1);
  const column = isWord(body[0], 'column') ? body.slice(skipped(body, 1, OPTIONAL)) : body;
  definitionFacts(table, column, schema);
}

function alterTable(tokens: readonly Token[], start: number, schema: SchemaFacts): number {
  const { name, next } = nameAt(tokens, skipped(tokens, start, OPTIONAL));
  const end = tokens.findIndex((token, index) => index >= next && token.value === ';');
  const actions = topLevelParts(tokens.slice(next, end < 0 ? tokens.length : end));
  for (const action of actions) {
    actionFacts(name, action, schema);
  }
  return end < 0 ? tokens.length : end;
}

type Target = { readonly constraint: boolean; readonly index: number; readonly at: number };

function dropChange(
  table: string | undefined,
  action: readonly Token[],
  { constraint, index, at }: Target,
): SchemaChange[] {
  const named = action[index];
  const kind = constraint ? 'drop-constraint' : 'drop-column';
  return named === undefined ? [] : [{ kind, table, name: named.word, at }];
}

function renameChange(
  table: string | undefined,
  action: readonly Token[],
  { constraint, index, at }: Target,
): SchemaChange[] {
  const named = action[index];
  if (isWord(named, 'to')) {
    return [{ kind: 'rename-table', table, to: nameAt(action, index + 1).name, at }];
  }
  const to = isWord(action[index + 1], 'to') ? action[index + 2]?.word : undefined;
  const kind = constraint ? 'rename-constraint' : 'rename-column';
  return named === undefined || to === undefined ? [] : [{ kind, table, name: named.word, to, at }];
}

function alteration(table: string | undefined, action: readonly Token[]): SchemaChange[] {
  const [verb] = action;
  if (verb === undefined || !(isWord(verb, 'drop') || isWord(verb, 'rename'))) {
    return [];
  }
  const constraint = isWord(action[1], 'constraint');
  const index = skipped(action, isWord(action[1], 'column') || constraint ? 2 : 1, OPTIONAL);
  const target = { constraint, index, at: verb.at };
  return isWord(verb, 'drop')
    ? dropChange(table, action, target)
    : renameChange(table, action, target);
}

function dropTables(tokens: readonly Token[], start: number, schema: SchemaFacts): number {
  const at = Number(tokens[start - 2]?.at);
  const names = topLevelParts(tokens.slice(skipped(tokens, start, OPTIONAL)));
  for (const part of names) {
    const { name } = nameAt(part, 0);
    schema.changes?.push({ kind: 'drop-table', table: name, at });
  }
  return tokens.length;
}

function createIndex(tokens: readonly Token[], start: number, schema: SchemaFacts): number {
  const at = skipped(tokens, skipped(tokens, start, INDEX_MODIFIERS), OPTIONAL);
  const on = tokens.findIndex((token, index) => index >= at && isWord(token, 'on'));
  if (on < 0 || on > at + 1) {
    return at;
  }
  const { name, next } = nameAt(tokens, skipped(tokens, on + 1, OPTIONAL));
  const open = isWord(tokens[next], 'using') ? next + 2 : next;
  schema.indexes.push({ table: name, columns: columnList(tokens, open) });
  return open;
}

function statementAt(tokens: readonly Token[], index: number, schema: SchemaFacts): number {
  const [first, second] = [tokens[index], tokens[index + 1]];
  if (isWord(first, 'alter') && isWord(second, TABLE_WORD)) {
    return alterTable(tokens, index + 2, schema);
  }
  if (isWord(first, 'drop') && isWord(second, TABLE_WORD)) {
    return dropTables(tokens, index + 2, schema);
  }
  if (!isWord(first, 'create')) {
    return index;
  }
  const kind = skipped(tokens, index + 1, TABLE_MODIFIERS);
  if (isWord(tokens[kind], TABLE_WORD)) {
    return createTable(tokens, kind + 1, schema);
  }
  const indexed = skipped(tokens, index + 1, new Set([UNIQUE]));
  return isWord(tokens[indexed], 'index') ? createIndex(tokens, indexed + 1, schema) : index;
}

function statementsOf(tokens: readonly Token[]): Token[][] {
  let current: Token[] = [];
  const statements = [current];
  for (const token of tokens) {
    if (token.value === ';' && !token.quoted) {
      current = [];
      statements.push(current);
    } else {
      current.push(token);
    }
  }
  return statements;
}

function statementFacts(tokens: readonly Token[], schema: SchemaFacts): void {
  let resume = 0;
  for (const index of tokens.keys()) {
    if (index >= resume && STATEMENT_VERBS.some((verb) => isWord(tokens[index], verb))) {
      resume = statementAt(tokens, index, schema) + 1;
    }
  }
}

function inDollarBody(text: string, offset: number): (at: number) => boolean {
  const bodies = [...text.matchAll(DOLLAR_BODY)].map(({ index, 0: body }) => [
    offset + index,
    offset + index + body.length,
  ]);
  return (at) => bodies.some(([start = 0, end = 0]) => at >= start && at < end);
}

export function sqlSchema(text: string, offset = 0): SchemaFacts {
  const changes: SchemaChange[] = [];
  const schema: SchemaFacts = { foreignKeys: [], indexes: [], changes };
  for (const tokens of statementsOf(tokensOf(text, offset))) {
    statementFacts(tokens, schema);
  }
  const conditional = inDollarBody(text, offset);
  return { ...schema, changes: changes.filter(({ at }) => !conditional(at)) };
}
