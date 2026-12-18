import { entityKey } from './scanning/names.mts';
import type { ReadText } from './fact-types.mts';

const WRITE_MARKER = new RegExp(
  [
    String.raw`@\w+\.(?:post|put|patch)\(`,
    String.raw`\b(?:app|router|server|api|route)\.(?:post|put|patch)\(`,
    String.raw`\b(?:req|request)\.(?:body|json|data|POST|get_json|form)\b`,
    String.raw`\bc\.(?:Bind|ShouldBind|BodyParser)\w*\(|\bShouldBind\w*\(|\bBindJSON\(`,
    String.raw`json\.NewDecoder\(\s*\w+\.Body`,
    String.raw`@api_view\b|\bawait\s+request\.json\(`,
    String.raw`@(?:Body|Post|Put|Patch)\b`,
  ].join('|'),
  'u',
);
const JVM_HANDLER = /@(?:PostMapping|PutMapping|PatchMapping|RequestMapping|POST|PUT|PATCH)\b/gu;
const JVM_BODY = /^\s*@(?:RequestBody|ModelAttribute)\b[^;{}=]*$/u;
const JVM_CLIENT = /@FeignClient\b|@HttpExchange\b|@RegisterRestClient\b/u;
const READ_ONLY_MAPPING = /^\s*\([^)]*\bmethod\s*=[^)]*\)/u;
const WRITE_METHOD = /RequestMethod\.(?:POST|PUT|PATCH)\b/u;
const NOT_SIGNATURE = /[{};]|\b(?:class|interface|record|enum)\b/u;
const ANNOTATION = /@\w+(?:\.\w+)*/gu;
const CALL_OPEN = /(@?)\b\w+\s*\(/gu;
const FAMILIES: readonly (readonly [string, RegExp])[] = [
  ['jvm', /\.(?:java|kt)$/u],
  ['node', /\.(?:ts|tsx|mts|cts|js|mjs|cjs|prisma)$/u],
  ['python', /\.py$/u],
  ['go', /\.go$/u],
];
const TEST_FOLDER = String.raw`(?:^|\/)(?:src\/test|tests?|__tests__|spec|fixtures?|testdata|e2e)\/`;
const TEST_FILE = String.raw`\.(?:test|spec)\.\w+$|Tests?\.(?:java|kt)$|_test\.go$|(?:^|\/)test_\w+\.py$`;
const TEST_PATH = new RegExp(`${TEST_FOLDER}|${TEST_FILE}`, 'u');
const WORD = /\b[A-Za-z_]\w{2,}\b/gu;
const SOURCE = /\.(?:java|kt|ts|tsx|mts|js|mjs|py|go)$/u;

export function isTestPath(file: string): boolean {
  return TEST_PATH.test(file);
}

function familyOf(file: string): string | undefined {
  return FAMILIES.find(([, pattern]) => pattern.test(file))?.[0];
}

export function boundIn(
  bound: ReadonlySet<string>,
  entities: readonly string[],
  files: readonly string[],
): boolean {
  const own = new Set(files.map(familyOf).filter((family) => family !== undefined));
  const families = own.size === 0 ? FAMILIES.map(([family]) => family) : [...own];
  return entities.some((entity) => families.some((family) => bound.has(`${family}:${entity}`)));
}

function wordKeys(text: string): string[] {
  return [...text.matchAll(WORD)].map(([word]) => entityKey(word));
}

const PAREN_DEPTH: ReadonlyMap<string, number> = new Map([
  ['(', 1],
  [')', -1],
]);

function closingParen(text: string, open: number): number {
  let depth = 0;
  for (const [offset, char] of text.slice(open).split('').entries()) {
    depth += PAREN_DEPTH.get(char) ?? 0;
    if (depth === 0) {
      return open + offset;
    }
  }
  return text.length;
}

function skipArguments(text: string, from: number): number {
  const next = /^\s*\(/u.exec(text.slice(from));
  return next === null ? from : closingParen(text, from + next[0].length - 1) + 1;
}

function callsFrom(text: string, from: number): IterableIterator<RegExpExecArray> {
  const calls = new RegExp(CALL_OPEN);
  calls.lastIndex = from;
  return text.matchAll(calls);
}

function parameterList(text: string, from: number): string {
  let gapStart = from;
  let resume = from;
  for (const call of callsFrom(text, from)) {
    if (call.index < resume) {
      continue;
    }
    const open = call.index + call[0].length - 1;
    if (NOT_SIGNATURE.test(text.slice(gapStart, call.index))) {
      return '';
    }
    const close = closingParen(text, open);
    gapStart = close + 1;
    if (call[1] !== '@') {
      return text.slice(open + 1, close);
    }
    resume = close + 1;
  }
  return '';
}

function isReadOnlyMapping(text: string, match: RegExpExecArray): boolean {
  const rest = text.slice(match.index + match[0].length);
  const mapping = READ_ONLY_MAPPING.exec(rest);
  return match[0] === '@RequestMapping' && mapping !== null && !WRITE_METHOD.test(mapping[0]);
}

function jvmBoundWords(text: string): string[] {
  if (JVM_CLIENT.test(text)) {
    return [];
  }
  const handlers = [...text.matchAll(JVM_HANDLER)]
    .filter((match) => !isReadOnlyMapping(text, match))
    .map((match) => parameterList(text, skipArguments(text, match.index + match[0].length)));
  const annotated = text.split(/[,()]/u).filter((parameter) => JVM_BODY.test(parameter));
  return [...handlers, ...annotated].flatMap((parameters) =>
    wordKeys(parameters.replaceAll(ANNOTATION, ' ')),
  );
}

function boundWords(file: string, text: string): string[] {
  if (familyOf(file) === 'jvm') {
    return jvmBoundWords(text);
  }
  return WRITE_MARKER.test(text) ? wordKeys(text) : [];
}

export function requestBoundNames(files: readonly string[], readText: ReadText): Set<string> {
  return new Set(
    files
      .filter((file) => SOURCE.test(file) && !isTestPath(file))
      .flatMap((file) => {
        const text = readText(file);
        const family = familyOf(file);
        return text === undefined || family === undefined
          ? []
          : boundWords(file, text).map((key) => `${family}:${key}`);
      }),
  );
}
