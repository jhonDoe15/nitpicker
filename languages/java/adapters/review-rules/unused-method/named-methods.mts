import { readFileSync } from 'node:fs';
import path from 'node:path';
import { firstGroups } from '../../../../../shared/lists/match-pairs.mts';
import { blankComments } from '../java-sources.mts';
import { wordsIn } from '../whole-build/public-declarations.mts';
import { DOCUMENT, textFilesUnder } from '../whole-build/text-files.mts';

export type UnusedMethod = {
  readonly owner: string;
  readonly method: string;
  readonly file: string;
  readonly isTested: boolean;
};

const CODE = /\.(?:java|kts?|groovy|gradle|scala)$/u;
const TEMPLATE =
  /\.(?:jspx?|jspf|tagx?|tld|ftlh?|vm|mustache|hbs|peb|jte|xhtml|zul)$|\/(?:webapp|templates|WEB-INF)\//iu;
const TESTS = /\/src\/[^/]*test[^/]*\//iu;
const CALLED = /(?<![\w$])([\w$]+)\s*(?:<[^<>;(){}]*>\s*)?\(/gu;
const DECLARED_AFTER: ReadonlyMap<string, RegExp> = new Map([
  ['.java', /(?:(?<![\w$])(?!(?:return|else|do|yield|assert)\s)[\w$]+|[\w$>\]?]>|\])\s+$/u],
  ['.kt', /(?<![\w$])fun\s+$/u],
  ['.kts', /(?<![\w$])fun\s+$/u],
]);
const NEAR = 80;
const REFERRED = /::\s*([\w$]+)/gu;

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

function namedIn(file: string, inProject: string): (method: UnusedMethod) => boolean {
  const raw = readFileSync(file, 'utf8');
  const words = new Set(wordsIn(raw));
  if (CODE.test(file)) {
    const isNamed = namedInCode(raw, path.extname(file), words);
    return (method) => !(method.isTested && TESTS.test(inProject)) && isNamed(method);
  }
  const isTemplate = TEMPLATE.test(inProject);
  return ({ owner, method }) => words.has(method) && (isTemplate || words.has(owner));
}

export function unnamedMethods<Method extends UnusedMethod>(
  projectRoot: string,
  methods: readonly Method[],
  judged: ReadonlySet<string> = new Set(),
): Method[] {
  function inProject(file: string): string {
    return `/${path.relative(projectRoot, file).replaceAll('\\', '/')}`;
  }
  function isRead(file: string): boolean {
    return !DOCUMENT.test(file) || TEMPLATE.test(inProject(file));
  }
  let left = [...methods];
  const files = left.length === 0 ? [] : textFilesUnder(projectRoot, isRead);
  for (const file of files.filter((name) => !judged.has(name))) {
    if (left.length === 0) {
      break;
    }
    const place = inProject(file);
    const isNamed = namedIn(file, place);
    left = left.filter((method) => `/${method.file}` === place || !isNamed(method));
  }
  return left;
}
