import { matchingClose } from '../../../../../shared/source-text/brackets/matching-close.mts';
import { declaredTypes, type Declared } from '../types/declared-types.mts';
import { statementRange } from './evidence/input-evidence.mts';
import { declarationHolding, type SourceView } from './evidence/method-headers.mts';

export type Logged = 'safe' | 'messages' | 'unknown';
export type Scope = { readonly view: SourceView; readonly isEnum: (name: string) => boolean };
type Site = Scope & { readonly offset: number };

const UNKNOWN = 'unknown';
const LOG_CALL = /(?<![\w$])[\w$]*[Ll][Oo][Gg][\w$]*\s*\.\s*(?:trace|debug|info|warn|error)\s*\(/gu;
const SAFE_TYPES = new Set(
  [
    'int long short byte boolean float double Integer Long Short Byte Boolean Float Double UUID',
    'Instant LocalDate LocalDateTime LocalTime OffsetDateTime ZonedDateTime Duration Period Year',
    'YearMonth MonthDay HttpStatus HttpStatusCode',
  ]
    .join(' ')
    .split(' '),
);
const RESPONSES = new Set(
  [
    'ResponseEntity ClientHttpResponse HttpResponse ClientResponse WebClientResponseException',
    'RestClientResponseException HttpStatusCodeException HttpClientErrorException',
    'HttpServerErrorException',
  ]
    .join(' ')
    .split(' '),
);
const LITERAL = /^(?:_+|-?\d[\w.]*|true|false|null)$/u;
const NAME = /^(?:this\.)?[a-zA-Z_$][\w$]*$/u;
const CONSTANT = /^([A-Z][\w$]*)\.[A-Z][A-Z0-9_]*$/u;
const STATUS_TYPES = new Set(['HttpStatus', 'HttpStatusCode']);
const FACTORY = new RegExp(
  [
    String.raw`^(?:System\.(?:currentTimeMillis|nanoTime)|UUID\.randomUUID`,
    String.raw`(?:Instant|LocalDate|LocalDateTime|OffsetDateTime|ZonedDateTime)\.now)\(\)$`,
  ].join('|'),
  'u',
);
const NUMBER_CALL =
  /^[\w$]+(?:\.[\w$]+(?:\(\))?)*\.(?:size|length|ordinal|hashCode|intValue|longValue)\(\)$/u;
const STATUS_CALL =
  /^([\w$]+)\.(?:getStatusCode|statusCode|getRawStatusCode|getStatusCodeValue)\(\)(?:\.value\(\))?$/u;
const TEXT_CALL = /^(?:String\.valueOf\((.+)\)|([\w$.]+)\.(?:toString|name)\(\))$/u;
const MESSAGE_CALL = /^([\w$]+)\.(?:getMessage|getLocalizedMessage)\(\)$/u;
const ECHOING = new RegExp(
  [
    'Parse|Json|Jackson|Xml|Yaml|Valid|Malformed|DateTime|Format|Argument|Binding|Readable|Convers',
    'Deserial|Mapping|Unmarshal|Syntax|Databind',
  ].join('|'),
  'u',
);
const BROAD = new Set(['Throwable', 'Exception', 'RuntimeException', 'IOException']);
const PARSING = new RegExp(
  [
    String.raw`(?<![\w$])(?:parse\w*|readValue|readTree|valueOf|fromString|decode|validate\w*)\s*\(`,
    String.raw`(?<![\w$])(?:deserialize|convert\w*)\s*\(`,
    String.raw`\bnew\s+(?:BigDecimal|BigInteger|URL|URI)\s*\(`,
  ].join('|'),
  'u',
);
const QUOTED = /"(?:[^"\\\r\n]|\\.)*"|'(?:[^'\\\r\n]|\\.)*'|\/\/[^\r\n]*|\/\*[\s\S]*?\*\//gu;

function topLevel(text: string, separator: string): [number, number][] {
  const parts: [number, number][] = [];
  let depth = 0;
  let start = 0;
  for (const [index, character] of Array.from(text).entries()) {
    depth += '([{'.includes(character) ? 1 : 0;
    depth -= ')]}'.includes(character) ? 1 : 0;
    if (depth === 0 && character === separator) {
      parts.push([start, index]);
      start = index + 1;
    }
  }
  return [...parts, [start, text.length]];
}

function split(text: string, separator: string): string[] {
  return topLevel(text, separator).map(([start, end]) => text.slice(start, end).trim());
}

/** A piece of the source with each literal written as `_`, so it stays one word, and without comments. */
function masked(piece: string): string {
  return piece.replaceAll(QUOTED, (text) => (text.startsWith('/') ? '' : '_'));
}

function blockEnd(clean: string, from: number): number {
  return matchingClose(clean, clean.indexOf('{', from), '{}');
}

/** Whether the catch at an offset belongs to the chain that follows the block ending at `end`. */
function chained(clean: string, end: number, clause: number): boolean {
  const next = /^\s*catch\s*\(/u.exec(clean.slice(end + 1));
  if (end === -1 || next === null) {
    return false;
  }
  const at = end + 1 + next[0].indexOf('catch');
  return at === clause || chained(clean, blockEnd(clean, at), clause);
}

/** The text of the `try` statement that owns a catch, up to the end of its block. */
function triedBy(clean: string, clause: number): string {
  for (const match of clean.slice(0, clause).matchAll(/\btry\b/gu)) {
    const resources = /^try\s*\(/u.exec(clean.slice(match.index));
    const from =
      resources === null
        ? match.index
        : matchingClose(clean, match.index + resources[0].length - 1);
    const end = blockEnd(clean, from);
    if (chained(clean, end, clause)) {
      return clean.slice(match.index, end);
    }
  }
  return clean.slice(0, clause);
}

/** How a catch parameter's message reads: undefined when the name is no catch parameter here. */
function caughtMessage({ view, offset }: Site, name: string): Logged | undefined {
  const before = view.clean.slice(0, offset);
  const header = String.raw`\bcatch\s*\(\s*(?:final\s+)?([\w$.\s|]+?)\s+${name.replaceAll('$', String.raw`\$`)}\s*\)\s*\{`;
  const clause = [...before.matchAll(new RegExp(header, 'gu'))].findLast((match) => {
    const close = matchingClose(view.clean, match.index + match[0].length - 1, '{}');
    return close === -1 || close > offset;
  });
  if (clause === undefined) {
    return undefined;
  }
  const types = String(clause[1])
    .split('|')
    .map((type) => type.trim().replace(/^.*\./su, ''));
  const tried = triedBy(view.clean, clause.index);
  const echoes = types.some(
    (type) => ECHOING.test(type) || (BROAD.has(type) && PARSING.test(tried)),
  );
  return echoes ? UNKNOWN : 'messages';
}

function safeDeclared(site: Site, { type, initializer }: Declared): boolean {
  if (type === 'var') {
    return initializer !== undefined && FACTORY.test(initializer);
  }
  return SAFE_TYPES.has(type) || site.isEnum(type);
}

function safeName(site: Site, name: string): boolean {
  const found = declaredTypes(site.view, name, site.offset);
  return found.length > 0 && found.every((declared) => safeDeclared(site, declared));
}

function statusOfResponse(site: Site, part: string): boolean {
  const receiver = STATUS_CALL.exec(part)?.[1];
  if (receiver === undefined) {
    return false;
  }
  const found = declaredTypes(site.view, receiver, site.offset);
  return found.length > 0 && found.every(({ type }) => RESPONSES.has(type));
}

function constantName(site: Site, part: string): boolean {
  const owner = CONSTANT.exec(part)?.[1];
  return owner !== undefined && (STATUS_TYPES.has(owner) || site.isEnum(owner));
}

function safety(safe: boolean): Logged {
  return safe ? 'safe' : UNKNOWN;
}

function wrappedName(part: string): string | undefined {
  const inner = TEXT_CALL.exec(part);
  const wrapped = inner?.[1] ?? inner?.[2];
  return wrapped !== undefined && NAME.test(wrapped) ? wrapped : undefined;
}

function callOperand(site: Site, part: string): Logged {
  const thrown = MESSAGE_CALL.exec(part)?.[1];
  if (thrown !== undefined) {
    return caughtMessage(site, thrown) ?? UNKNOWN;
  }
  const wrapped = wrappedName(part);
  if (wrapped !== undefined) {
    return safety(safeName(site, wrapped));
  }
  return safety(constantName(site, part) || statusOfResponse(site, part));
}

function operand(site: Site, part: string): Logged {
  if (part.includes('?')) {
    return UNKNOWN;
  }
  if (LITERAL.test(part) || FACTORY.test(part) || NUMBER_CALL.test(part)) {
    return 'safe';
  }
  if (NAME.test(part)) {
    return caughtMessage(site, part) ?? safety(safeName(site, part));
  }
  return callOperand(site, part);
}

function combined(found: readonly Logged[]): Logged {
  if (found.includes(UNKNOWN)) {
    return UNKNOWN;
  }
  return found.includes('messages') ? 'messages' : 'safe';
}

/** What the one log call of the statement at a line writes besides its own text. */
export function loggedValues(scope: Scope, line: number): Logged {
  const { view } = scope;
  if (view.starts[line - 1] === undefined) {
    return UNKNOWN;
  }
  const [start, end] = statementRange(view, line);
  const calls = [...view.clean.slice(start, end).matchAll(LOG_CALL)];
  const [call] = calls;
  if (
    call === undefined ||
    calls.length > 1 ||
    declarationHolding(view, start + call.index) === undefined
  ) {
    return UNKNOWN;
  }
  const open = start + call.index + call[0].length - 1;
  const close = matchingClose(view.clean, open);
  if (close === -1) {
    return UNKNOWN;
  }
  const site = { ...scope, offset: open };
  const values = split(masked(view.source.slice(open + 1, close)), ',').flatMap((argument) =>
    split(argument, '+'),
  );
  return combined(values.map((value) => operand(site, value)));
}
