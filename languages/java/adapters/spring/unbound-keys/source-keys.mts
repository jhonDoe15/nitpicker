import { readFileSync } from 'node:fs';
import {
  blankComments,
  blankLiterals,
  sourceFilesUnder,
} from '../../review-rules/java-sources.mts';
import { valueOr } from '../spring-config-files.mts';
import { closingIndex, stringLiterals } from './classes/source-structure.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import { escapeRegExp } from '../typed/shared-views.mts';
import type {
  EvaluatedKey,
  ReferenceKeys,
  ReferencedInput,
  SourceText,
  UnboundSource,
} from '../typed/unbound-types.mts';

const TEXT_BLOCK = /"""[\s\S]*?"""/g;
const STRING_LITERAL = /"""[\s\S]*?"""|"(?:\\.|[^"\\\n])*"/g;
const SOURCE_EXTENSIONS = ['.java', '.kt'];
const RESOURCE_EXTENSIONS = ['.properties', '.yml', '.yaml', '.xml', '.json', '.conf', '.sql'];
const PLACEHOLDER = /\$\{([^}:]+)/gu;
const LOGGING_SOURCE = /\bsource\s*=\s*"([^"]+)"/gu;
const READ_CALL =
  /\b(?:getProperty|getRequiredProperty|containsProperty)(?:<[^>]*>)?\s*\(\s*"([^"]+)"\s*([,)+])/gu;
const BIND_CALL = /\.\s*bind(?:<[^>]*>)?\s*\(\s*"([^"]+)"/gu;
const CONSTANT_DECLARATION = new RegExp(
  String.raw`\b(?:static\s+final\s+String|const\s+val)\s+([A-Z][A-Z\d_]*)\s*` +
    String.raw`(?::\s*String\s*)?=\s*"([^"\\$\n]*)"` +
    String.raw`(?=[ \t]*(?:[;})]|\r?\n|\r|$))`,
  'gu',
);
const IDENTIFIER_READ =
  /\b(getProperty|getRequiredProperty|containsProperty)(?:<[^>]*>)?\s*\(\s*([A-Za-z_][^,()]*)[,)]/gu;
const IDENTIFIER_BIND = /\.\s*bind(?:<[^>]*>)?\s*\(\s*([A-Za-z_][^,()]*)[,)]/gu;
const CONDITION = /@(?:[\w.]*\.)?ConditionalOn\w*Property\s*\(/gu;
const ENDPOINT =
  /@(?:[\w.]*\.)?(?:\w*Endpoint|ConditionalOnEnabled\w+)\s*\(\s*(?:id\s*=\s*|value\s*=\s*)?"([^"]+)"/gu;

export function readSource(file: string): UnboundSource {
  const raw = valueOr('', () => readFileSync(file, 'utf8'));
  const text = blankComments(raw);
  return { file, text, code: blankLiterals(raw), kotlin: file.endsWith('.kt') };
}

export function sourcesUnder(projectRoot: string, roots: readonly string[]): UnboundSource[] {
  const files = [...new Set(roots)].flatMap((root) =>
    sourceFilesUnder(`${projectRoot}/${root}`, SOURCE_EXTENSIONS),
  );
  return [...new Set(files)].map(readSource);
}

function attributeStrings(argumentsText: string, name: string): string[] {
  const attribute = new RegExp(String.raw`\b${escapeRegExp(name)}\s*=\s*`, 'u').exec(argumentsText);
  if (attribute === null) {
    return [];
  }
  const rest = argumentsText.slice(attribute.index + attribute[0].length);
  const value = /^[[{]/u.test(rest)
    ? rest.slice(0, closingIndex(rest, 0) + 1)
    : (rest.split(',')[0] ?? '');
  return stringLiterals(value).map(({ value: literal }) => literal);
}

function conditionKeys(text: string, code: string): string[] {
  return [...code.matchAll(CONDITION)].flatMap((match) => {
    const open = match.index + match[0].length - 1;
    const argumentsText = text.slice(open + 1, closingIndex(code, open));
    const prefix = attributeStrings(argumentsText, 'prefix')[0];
    const named = [
      ...attributeStrings(argumentsText, 'name'),
      ...attributeStrings(argumentsText, 'value'),
    ];
    const names =
      named.length > 0
        ? named
        : [/^\s*"([^"]*)"/u.exec(argumentsText)?.[1]].filter((first): first is string =>
            Boolean(first),
          );
    return names.map((name) =>
      prefix === undefined ? name : `${prefix.replace(/\.$/u, '')}.${name}`,
    );
  });
}

function endpointKeys(text: string): string[] {
  return [...text.matchAll(ENDPOINT)].flatMap(([, id = '']) => [
    `management.endpoint.${id}`,
    `management.health.${id}`,
  ]);
}

function isDynamic([, key = '', next]: RegExpExecArray): boolean {
  return next === '+' || /[$%]/u.test(key);
}

function staticPart(key: string): string {
  const dynamic = key.search(/[$%]/u);
  return dynamic < 0 ? key : key.slice(0, key.lastIndexOf('.', dynamic) + 1);
}

function declaredIn(texts: readonly string[]): Map<string, string> {
  const values = new Map<string, Set<string>>();
  for (const text of texts) {
    for (const [, name = '', value = ''] of text.matchAll(CONSTANT_DECLARATION)) {
      values.set(name, (values.get(name) ?? new Set<string>()).add(value));
    }
  }
  const unique: [string, string][] = [];
  for (const [name, found] of values) {
    const [only, ...rest] = found;
    if (only !== undefined && rest.length === 0) {
      unique.push([name, only]);
    }
  }
  return new Map(unique);
}

function evaluated(expression: string, constants: ReadonlyMap<string, string>): EvaluatedKey {
  let value = '';
  for (const token of expression.split('+').map((part) => part.trim())) {
    const resolved =
      /^"([^"]*)"$/u.exec(token)?.[1] ?? constants.get(token.slice(token.lastIndexOf('.') + 1));
    if (resolved === undefined) {
      return { value, complete: false };
    }
    value += resolved;
  }
  return { value, complete: true };
}

function blankedInPlace(text: string, pattern: RegExp): string {
  return text.replace(pattern, (literal) => literal.replace(/[^\n]/g, ' '));
}

function declarable(text: string): string {
  return blankedInPlace(text, TEXT_BLOCK);
}

function argumentOf(text: string, match: RegExpExecArray): string {
  const argument = textOf(match.at(-1));
  const start = match.index + match[0].length - 1 - argument.length;
  return text.slice(start, start + argument.length);
}

function readKeys(
  scan: string,
  text: string,
  constants: ReadonlyMap<string, string>,
): ReferenceKeys {
  const presence: string[] = [];
  const exact: string[] = [];
  const open: string[] = [];
  for (const match of scan.matchAll(IDENTIFIER_READ)) {
    const { value, complete } = evaluated(argumentOf(text, match), constants);
    const presenceCheck = match[1] === 'containsProperty';
    if (complete && presenceCheck) {
      presence.push(value);
    } else if (complete) {
      exact.push(value);
    } else if (!presenceCheck && value.includes('.')) {
      open.push(value);
    }
  }
  return { exact, open, presence };
}

function boundKeys(scan: string, text: string, constants: ReadonlyMap<string, string>): string[] {
  return [...scan.matchAll(IDENTIFIER_BIND)]
    .map((match) => evaluated(argumentOf(text, match), constants))
    .filter(({ value, complete }) => complete || value.includes('.'))
    .map(({ value }) => value);
}

function constantKeys(text: string, constants: ReadonlyMap<string, string>): ReferenceKeys {
  const scan = blankedInPlace(text, STRING_LITERAL);
  const read = readKeys(scan, text, constants);
  return { ...read, open: [...read.open, ...boundKeys(scan, text, constants)] };
}

function sourceKeys(
  { text, code }: SourceText,
  shared: ReadonlyMap<string, string>,
): ReferenceKeys {
  const reads = [...text.matchAll(READ_CALL)];
  const named = constantKeys(text, new Map([...shared, ...declaredIn([declarable(text)])]));
  return {
    presence: named.presence,
    exact: [
      ...named.exact,
      ...[...text.matchAll(PLACEHOLDER)].map(([, key = '']) => key),
      ...reads.filter((read) => !isDynamic(read)).map(([, key = '']) => key),
      ...conditionKeys(text, code),
    ],
    open: [
      ...reads
        .filter(isDynamic)
        .map(([, key = '']) => staticPart(key))
        .filter((key) => key.includes('.')),
      ...named.open,
      ...[...text.matchAll(BIND_CALL)].map(([, key = '']) => key),
      ...endpointKeys(text),
    ],
  };
}

function resourceKeys(file: string): string[] {
  const text = valueOr('', () => readFileSync(file, 'utf8'));
  return [...text.matchAll(PLACEHOLDER), ...text.matchAll(LOGGING_SOURCE)].map(
    ([, key = '']) => key,
  );
}

export function relaxedKeys(keys: readonly string[]): string[] {
  return keys
    .map((key) => key.trim())
    .filter((key) => /^[\w.[\]-]+$/u.test(key))
    .map((key) => key.replace(/\.+$/u, ''));
}

export function referencedKeys({
  projectRoot,
  sources,
  resourceRoots,
}: ReferencedInput): ReferenceKeys {
  const shared = declaredIn(sources.map(({ text }) => declarable(text)));
  const found = sources.map((source) => sourceKeys(source, shared));
  const resources = resourceRoots.flatMap((root) =>
    sourceFilesUnder(`${projectRoot}/${root}`, RESOURCE_EXTENSIONS),
  );
  return {
    exact: relaxedKeys([
      ...found.flatMap(({ exact }) => exact),
      ...[...new Set(resources)].flatMap(resourceKeys),
    ]),
    open: relaxedKeys(found.flatMap(({ open }) => open)),
    presence: relaxedKeys(found.flatMap(({ presence }) => presence)),
  };
}
