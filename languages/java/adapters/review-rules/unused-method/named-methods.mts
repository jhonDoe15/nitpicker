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
const CALLED = /([\w$]+)\s*(?:<[^<>;(){}]*>\s*)?\(/gu;
const REFERRED = /::\s*([\w$]+)/gu;

function isRead(file: string): boolean {
  return CODE.test(file) || TEMPLATE.test(file) || !DOCUMENT.test(file);
}

function namedInCode(raw: string, words: ReadonlySet<string>): (method: UnusedMethod) => boolean {
  const code = blankComments(raw);
  const called = new Set([...firstGroups(code, CALLED), ...firstGroups(code, REFERRED)]);
  return ({ owner, method }) => words.has(owner) && called.has(method);
}

function namedIn(file: string): (method: UnusedMethod) => boolean {
  const raw = readFileSync(file, 'utf8');
  const words = new Set(wordsIn(raw));
  if (CODE.test(file)) {
    const isNamed = namedInCode(raw, words);
    return (method) => !(method.isTested && TESTS.test(file)) && isNamed(method);
  }
  const isTemplate = TEMPLATE.test(file);
  return ({ owner, method }) => words.has(method) && (isTemplate || words.has(owner));
}

export function unnamedMethods<Method extends UnusedMethod>(
  projectRoot: string,
  methods: readonly Method[],
): Method[] {
  let left = [...methods];
  for (const file of left.length === 0 ? [] : textFilesUnder(projectRoot, isRead)) {
    const isNamed = namedIn(file);
    const relative = path.relative(projectRoot, file).replaceAll('\\', '/');
    left = left.filter((method) => method.file === relative || !isNamed(method));
  }
  return left;
}
