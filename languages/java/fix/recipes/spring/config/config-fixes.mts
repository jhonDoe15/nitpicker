import { isSensitiveEndpoint as untypedIsSensitiveEndpoint } from '../../../../adapters/spring/config-rules/actuator.mts';
import { stripBracketsAndQuotes as untypedStripBracketsAndQuotes } from '../../../../adapters/spring/spring-config-files.mts';
import { relaxKey as untypedRelaxKey } from '../../../../adapters/spring/spring-config-parser.mts';
import {
  isLiteralSecret as untypedIsLiteralSecret,
  placeholderDefault as untypedPlaceholderDefault,
  resolveDefaults as untypedResolveDefaults,
  secretVariable as untypedSecretVariable,
} from '../../../../adapters/spring/spring-secrets.mts';
import { callUntyped } from '../../../../adapters/typed/java-values.mts';
import { textOf } from '../../../../../../shared/values/readers.mts';
import type { ConfigTarget, Operation, SpringEntry } from './config-types.mts';

const isSensitiveEndpoint: (endpoint: string) => boolean = untypedIsSensitiveEndpoint;
const stripBracketsAndQuotes: (text: string) => string = untypedStripBracketsAndQuotes;
const relaxKey: (key: string) => string = untypedRelaxKey;
const isLiteralSecret: (key: string, value: string) => boolean = untypedIsLiteralSecret;
const secretVariable: (key: string) => string = untypedSecretVariable;

function placeholderDefault(value: string): string {
  return textOf(callUntyped(untypedPlaceholderDefault, value));
}

function resolveDefaults(value: string): string {
  return textOf(callUntyped(untypedResolveDefaults, value));
}

const DISABLED = 'false';
const GENERATE_DDL = relaxKey('spring.jpa.generate-ddl');
const INCLUDE_EXCEPTION = relaxKey('server.error.include-exception');
const EXPOSURE = relaxKey('management.endpoints.web.exposure.include');
const DEFAULT_ACCESS = relaxKey('management.endpoints.access.default');
const ACTIVE = relaxKey('spring.profiles.active');
const VARIABLE = /^[A-Z][A-Z0-9_]*$/;

const OPENER = /\$\{[^}:]*:/gy;
const DEFAULT_OPENER = /^\$\{[^${}:]*:/;
const LIST_TOKEN = /\$\{|\}|,|[^$},]+|\$/g;

function closingBrace(text: string, open: number, opens: (index: number) => boolean): number {
  let depth = 0;
  for (const match of text.slice(open).matchAll(/[{}]/g)) {
    const index = open + match.index;
    depth += Number(opens(index)) - Number(match[0] === '}');
    if (depth === 0) {
      return index;
    }
  }
  return -1;
}

function endsAt(core: string, open: number, end: number): boolean {
  const braces = closingBrace(core, open, (index) => core[index] === '{');
  const placeholders = closingBrace(core, open, (index) => core.startsWith('${', index - 1));
  return braces === end || placeholders === end;
}

function openers(core: string): string[] {
  const found = [...core.matchAll(OPENER)];
  const stray = found.findIndex(
    (match, depth) => !endsAt(core, match.index + 1, core.length - 1 - depth),
  );
  return found.slice(0, stray === -1 ? found.length : stray).map(([text]) => text);
}

function mixesText(value: string): boolean {
  const core = value.trim();
  if (!core.includes('${')) {
    return false;
  }
  return !core.startsWith('${') || openers(core).length === 0;
}

function withinSpaces(value: string, change: (core: string, found: string[]) => string): string {
  const core = value.trim();
  const found = openers(core);
  return found.length === 0 ? value : value.replace(core, () => change(core, found));
}

function withDefault(value: string, replacement: string): string {
  const core = value.trim();
  const found = openers(core);
  return found.length === 0
    ? replacement
    : value.replace(core, () => `${found.join('')}${replacement}${'}'.repeat(found.length)}`);
}

function withoutDefault(value: string): string {
  return withinSpaces(value, (_, found) => {
    const last = found.at(-1) ?? '';
    const kept = found.slice(0, -1).join('');
    return `${kept}${last.slice(0, -1)}}${'}'.repeat(found.length - 1)}`;
  });
}

function exposureItems(value: string): string[] {
  return stripBracketsAndQuotes(value)
    .split(',')
    .map((item) => item.trim())
    .filter((item) => item !== '');
}

function isSensitive(item: string): boolean {
  const name = item.toLowerCase();
  return name === '*' || isSensitiveEndpoint(name);
}

function isOffending(item: string): boolean {
  return exposureItems(resolveDefaults(item)).some(isSensitive);
}

function topLevelItems(value: string): string[] {
  let item = '';
  const items: string[] = [];
  let depth = 0;
  for (const token of value.match(LIST_TOKEN) ?? []) {
    if (token === ',' && depth === 0) {
      items.push(item);
      item = '';
    } else {
      depth = Math.max(0, depth + Number(token === '${') - Number(token === '}'));
      item += token;
    }
  }
  return [...items, item].map((text) => text.trim()).filter((text) => text !== '');
}

type Level = {
  readonly list: string;
  readonly opener: string;
  readonly parts: string[];
  readonly into: string[];
  readonly at: number;
};

function defaultedPlaceholder(item: string): Pick<Level, 'list' | 'opener'> | undefined {
  const opener = DEFAULT_OPENER.exec(item)?.[0];
  return opener === undefined || closingBrace(item, 1, (at) => item[at] === '{') !== item.length - 1
    ? undefined
    : { opener, list: item.slice(opener.length, -1) };
}

function keepItem(item: string, parts: string[], levels: Level[]): boolean {
  if (!isOffending(item)) {
    parts.push(item);
    return true;
  }
  const inner = defaultedPlaceholder(item);
  if (inner !== undefined) {
    levels.push({ ...inner, parts: [], into: parts, at: parts.push(item) - 1 });
    return true;
  }
  return !item.includes('${');
}

function narrowedParts(list: string): string[] | undefined {
  const narrowed: string[] = [];
  const levels: Level[] = [{ list, opener: '', parts: narrowed, into: [], at: 0 }];
  for (const { list: items, parts } of levels) {
    if (!topLevelItems(items).every((item) => keepItem(item, parts, levels))) {
      return undefined;
    }
  }
  for (const { opener, parts, into, at } of levels.slice(1).toReversed()) {
    into[at] = `${opener}${parts.join(',') || 'health'}}`;
  }
  return narrowed;
}

export function narrowedValue(value: string): string | undefined {
  return isOffending(value) ? narrowedParts(stripBracketsAndQuotes(value))?.join(',') : value;
}

export function narrowedFlow(tokens: readonly string[]): string | undefined {
  const narrowed = tokens.map((token) => {
    const item = token.replaceAll(/^["']|["']$/g, '');
    const to = narrowedValue(item);
    return to === undefined || to === '' ? to : token.replace(item, () => to);
  });
  if (!narrowed.every((token) => token !== undefined)) {
    return undefined;
  }
  const kept = narrowed.filter((token) => token !== '');
  const first = tokens.slice(0, 1).join('');
  const quote = /^["']/.test(first) ? first.charAt(0) : '';
  return `[${(kept.length === 0 ? [`${quote}health${quote}`] : kept).join(', ')}]`;
}

function value(to: string): Operation {
  return { kind: 'value', to: (old) => withDefault(old, to) };
}

function actuatorOperation(key: string): Operation {
  if (key === EXPOSURE) {
    return { kind: 'narrow' };
  }
  if (key === DEFAULT_ACCESS) {
    return value('read-only');
  }
  return key.endsWith('.access') ? value('none') : { kind: 'remove' };
}

function secretOperation(entry: SpringEntry): Operation {
  if (!isLiteralSecret(entry.key, entry.value)) {
    return { skip: 'the credential sits inside a URL; move it into a placeholder by hand' };
  }
  const name = secretVariable(entry.key);
  if (mixesText(entry.value)) {
    return { skip: 'the value mixes text and placeholders; change it by hand' };
  }
  if (entry.value.trim().startsWith('${')) {
    return { kind: 'value', to: withoutDefault };
  }
  return VARIABLE.test(name)
    ? { kind: 'value', to: () => `\${${name}}` }
    : { skip: `${name} is not a usable environment variable name` };
}

function profileOperation(key: string): Operation {
  return key === ACTIVE
    ? { kind: 'rename', from: 'active', to: 'default' }
    : { skip: 'name the profiles in a spring.profiles.group entry by hand' };
}

export function operationFor({ rule, entry }: Pick<ConfigTarget, 'rule' | 'entry'>): Operation {
  if (entry === undefined) {
    return { kind: 'insert' };
  }
  const key = relaxKey(entry.key);
  const effective = placeholderDefault(entry.value.trim()).toLowerCase();
  switch (rule) {
    case 'ddl-auto':
      return value(key === GENERATE_DDL ? DISABLED : 'validate');
    case 'open-in-view':
      return value(DISABLED);
    case 'error-details':
      return value(key === INCLUDE_EXCEPTION ? DISABLED : 'never');
    case 'actuator-exposure':
      return actuatorOperation(key);
    case 'unsafe-diagnostics':
      return effective === 'always' ? value('when-authorized') : { kind: 'remove' };
    case 'literal-secret':
      return secretOperation(entry);
    case 'active-profile':
      return profileOperation(key);
    default:
      return { kind: 'remove' };
  }
}
