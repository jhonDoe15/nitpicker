import { readFileSync } from 'node:fs';
import path from 'node:path';
import { firstGroups } from '../../../../../shared/lists/match-pairs.mts';
import { blankComments } from '../java-sources.mts';
import { wordsIn } from '../whole-build/public-declarations.mts';
import { textFilesUnder } from '../whole-build/text-files.mts';

export type UnusedMethod = {
  readonly owner: string;
  readonly method: string;
  readonly file: string;
  readonly isTested: boolean;
};

const CODE = /\.(?:java|kts?|groovy|gradle|scala)$/u;
const TEMPLATE =
  /\.(?:jspx?|jspf|tagx?|tld|ftlh?|vm|mustache|hbs|peb|jte|xhtml|zul)$|\/(?:webapp|templates|WEB-INF)\//iu;
const DOCUMENT = /\.(?:md|markdown|adoc|rst|html?)$/iu;
const TESTS = /\/src\/[^/]*test[^/]*\//iu;
const CALLED = /(?<![\w$])([\w$]+)\s*(?:<[^<>;(){}]*>\s*)?\(/gu;
const DECLARED_AFTER: ReadonlyMap<string, RegExp> = new Map([
  ['.java', /(?:(?<![\w$])(?!(?:return|else|do|yield|assert)\s)[\w$]+|[\w$>\]?]>|\])\s+$/u],
  ['.kt', /(?<![\w$])fun\s+$/u],
  ['.kts', /(?<![\w$])fun\s+$/u],
]);
const NEAR = 80;
const REFERRED = /::\s*([\w$]+)/gu;

function isRead(file: string): boolean {
  return TEMPLATE.test(file) || !DOCUMENT.test(file);
}

function callsIn(code: string, extension: string): string[] {
  const declaredAfter = DECLARED_AFTER.get(extension);
  return [...code.matchAll(CALLED)]
    .filter(({ index }) => !declaredAfter?.test(code.slice(Math.max(0, index - NEAR), index)))
    .flatMap((match) => match.slice(1));
}

function namedInCode(
  raw: string,
  extension: string,
  words: ReadonlySet<string>,
): (method: UnusedMethod) => boolean {
  const code = blankComments(raw);
  const called = new Set([...callsIn(code, extension), ...firstGroups(code, REFERRED)]);
  return ({ owner, method }) => words.has(owner) && called.has(method);
}

function namedIn(projectRoot: string, file: string): (method: UnusedMethod) => boolean {
  const raw = readFileSync(path.join(projectRoot, file), 'utf8');
  const words = new Set(wordsIn(raw));
  if (CODE.test(file)) {
    const isNamed = namedInCode(raw, path.extname(file), words);
    return (method) => !(method.isTested && TESTS.test(`/${file}`)) && isNamed(method);
  }
  const isTemplate = TEMPLATE.test(`/${file}`);
  return ({ owner, method }) => words.has(method) && (isTemplate || words.has(owner));
}

export function unnamedMethods<Method extends UnusedMethod>(
  projectRoot: string,
  methods: readonly Method[],
): Method[] {
  let left = [...methods];
  const files = left.length === 0 ? [] : textFilesUnder(projectRoot, isRead);
  for (const file of files) {
    if (left.length === 0) {
      break;
    }
    const relative = path.relative(projectRoot, file).replaceAll('\\', '/');
    const isNamed = namedIn(projectRoot, relative);
    left = left.filter((method) => method.file === relative || !isNamed(method));
  }
  return left;
}
