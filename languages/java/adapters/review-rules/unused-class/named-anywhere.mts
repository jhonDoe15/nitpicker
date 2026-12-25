import { readFileSync } from 'node:fs';
import path from 'node:path';
import { lastOf } from '../../../../../shared/lists/lists.mts';
import { firstGroups } from '../../../../../shared/lists/match-pairs.mts';
import { LITERAL } from '../needless-public/outside-names.mts';
import { wordsIn } from '../whole-build/public-declarations.mts';
import { blankLiterals } from '../java-sources.mts';
import { isNamedElsewhere, type ProjectText } from '../project-texts.mts';
import { DOCUMENT, isOwnFile, textFilesUnder } from '../whole-build/text-files.mts';
import type { Declaration, WholeBuild } from '../whole-build/whole-build.mts';

const JAVA = '.java';
const CODE = /\.(?:java|kt|groovy|scala)$/u;
const PUT_TOGETHER = /"([\w$.]+\.)(?:"\s*\+|%|\{|\$)/gu;
const BRACE = /[{}]/gu;
const SEPARATOR = /[./$]/u;

export type Named = { readonly names: readonly string[] };
export type Texts = {
  readonly files: ReadonlyMap<string, readonly ProjectText[]>;
  readonly spelled: ReadonlySet<string>;
  readonly packages: ReadonlySet<string>;
  readonly prefixes: readonly string[];
};

function namesIn(text: string): string[] {
  return wordsIn(text).flatMap((word) => [word, ...(word.includes('$') ? word.split('$') : [])]);
}

function filesNaming(
  texts: readonly ProjectText[],
  simpleNames: ReadonlySet<string>,
): Map<string, ProjectText[]> {
  const mentions = texts.flatMap((text) =>
    [...new Set(namesIn(text.named))]
      .filter((word) => simpleNames.has(word))
      .map((word) => ({ word, text })),
  );
  return new Map(
    [...Map.groupBy(mentions, ({ word }) => word)].map(([word, found]) => [
      word,
      found.map(({ text }) => text),
    ]),
  );
}

function namedIn(texts: readonly ProjectText[], simpleNames: ReadonlySet<string>): Texts {
  const files = filesNaming(texts, simpleNames);
  const code = texts.filter((text) => text.code !== undefined);
  const literals = code.flatMap(({ named }) => firstGroups(named, LITERAL));
  const outsideJava = [...files]
    .filter(([, found]) => found.some(({ file }) => !file.endsWith(JAVA)))
    .map(([word]) => word);
  return {
    files,
    spelled: new Set([
      ...outsideJava,
      ...literals.map((literal) => lastOf(literal.split(SEPARATOR), literal)),
    ]),
    packages: new Set(literals),
    prefixes: code.flatMap(({ named }) => firstGroups(named, PUT_TOGETHER)),
  };
}

function isOther(file: string): boolean {
  return !(CODE.test(file) || DOCUMENT.test(path.basename(file)));
}

function withoutOtherFiles<Candidate extends Named>(
  projectRoot: string,
  candidates: readonly Candidate[],
): Candidate[] {
  let left = [...candidates];
  for (const file of left.length === 0 ? [] : textFilesUnder(projectRoot, isOther)) {
    const words = new Set(namesIn(readFileSync(file, 'utf8')));
    left = left.filter(({ names }) => !names.some((name) => words.has(name)));
    if (left.length === 0) {
      break;
    }
  }
  return left;
}

export function ownText(code: string, start: number): string {
  let depth = 0;
  for (const { 0: brace, index } of code.slice(start).matchAll(BRACE)) {
    depth += brace === '{' ? 1 : -1;
    if (depth === 0) {
      return code.slice(start, start + index);
    }
  }
  return code.slice(start);
}

function lineStart(code: string, line: number): number {
  return code
    .split('\n')
    .slice(0, line - 1)
    .join('\n').length;
}

export function mentions(code: string, name: string): number {
  return wordsIn(code).filter((word) => word === name).length;
}

function isNamedBesideGroup(
  { simpleName, source }: Declaration,
  group: readonly Declaration[],
): boolean {
  if (source.types.length < 2) {
    return false;
  }
  const code = blankLiterals(source.text);
  const own = group
    .filter((member) => member.source === source)
    .map(({ type }) => mentions(ownText(code, lineStart(code, type.line)), simpleName));
  return mentions(code, simpleName) > own.reduce((sum, count) => sum + count, 0);
}

function filesOnlyOf(group: readonly Declaration[]): ReadonlySet<string> {
  const members = Map.groupBy(group, ({ source }) => source);
  return new Set(
    [...members]
      .filter(([{ types }, found]) => types.length === found.length)
      .map(([{ file }]) => file),
  );
}

export function isNamedOutsideCode(
  { spelled, packages, prefixes }: Texts,
  { packageName, simpleName }: Pick<Declaration, 'packageName' | 'simpleName'>,
): boolean {
  return (
    spelled.has(simpleName) ||
    packages.has(packageName) ||
    prefixes.some((prefix) => `${packageName}.`.startsWith(prefix))
  );
}

function isNamedIn(texts: Texts, group: readonly Declaration[]): boolean {
  const own = filesOnlyOf(group);
  return group.some((declaration) => {
    const { className, simpleName, source } = declaration;
    const naming = (texts.files.get(simpleName) ?? []).filter(({ file }) => !own.has(file));
    return (
      isNamedOutsideCode(texts, declaration) ||
      isNamedElsewhere(naming, { file: source.file, className }) ||
      isNamedBesideGroup(declaration, group)
    );
  });
}

export function unnamed<Candidate extends Named>(
  candidates: readonly Candidate[],
  { projectRoot, texts }: { readonly projectRoot: string; readonly texts: readonly ProjectText[] },
  isNamed: (texts: Texts, candidate: Candidate) => boolean,
): Candidate[] {
  if (candidates.length === 0) {
    return [];
  }
  const named = namedIn(
    texts.filter(({ file }) => !isOwnFile(file)),
    new Set(candidates.flatMap(({ names }) => names)),
  );
  return withoutOtherFiles(
    projectRoot,
    candidates.filter((candidate) => !isNamed(named, candidate)),
  );
}

export function unnamedGroups(
  groups: readonly (readonly Declaration[])[],
  build: Pick<WholeBuild, 'projectRoot' | 'texts'>,
): (readonly Declaration[])[] {
  return unnamed(
    groups.map((group) => ({ group, names: group.map(({ simpleName }) => simpleName) })),
    { projectRoot: build.projectRoot, texts: build.texts() },
    (texts, { group }) => isNamedIn(texts, group),
  ).map(({ group }) => group);
}
