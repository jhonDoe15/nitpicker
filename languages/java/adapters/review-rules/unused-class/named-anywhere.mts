import { readFileSync } from 'node:fs';
import path from 'node:path';
import { lastOf } from '../../../../../shared/lists/lists.mts';
import { firstGroups } from '../../../../../shared/lists/match-pairs.mts';
import { LITERAL } from '../needless-public/outside-names.mts';
import { wordsIn } from '../whole-build/public-declarations.mts';
import { blankLiterals } from '../java-sources.mts';
import { isNamedElsewhere, type ProjectText } from '../project-texts.mts';
import { isOwnFile, textFilesUnder } from '../whole-build/text-files.mts';
import type { Declaration } from '../whole-build/whole-build.mts';

const JAVA = '.java';
const CODE = /\.(?:java|kt|groovy|scala)$/u;
const DOCUMENT = /\.(?:md|markdown|adoc|rst|html?)$/iu;
const PUT_TOGETHER = /"([\w$.]+\.)(?:"\s*\+|%|\{|\$)/gu;
const BRACE = /[{}]/gu;
const SEPARATOR = /[./$]/u;

type Named = {
  readonly files: ReadonlyMap<string, readonly ProjectText[]>;
  readonly spelled: ReadonlySet<string>;
  readonly packages: ReadonlySet<string>;
  readonly prefixes: readonly string[];
};

function filesNaming(
  texts: readonly ProjectText[],
  simpleNames: ReadonlySet<string>,
): Map<string, ProjectText[]> {
  const mentions = texts.flatMap((text) =>
    [...new Set(wordsIn(text.named))]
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

function namedIn(texts: readonly ProjectText[], simpleNames: ReadonlySet<string>): Named {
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

function withoutOtherFiles(
  projectRoot: string,
  declarations: readonly Declaration[],
): Declaration[] {
  let left = [...declarations];
  for (const file of left.length === 0 ? [] : textFilesUnder(projectRoot, isOther)) {
    const words = new Set(wordsIn(readFileSync(file, 'utf8')));
    left = left.filter(({ simpleName }) => !words.has(simpleName));
    if (left.length === 0) {
      break;
    }
  }
  return left;
}

function ownText(code: string, line: number): string {
  const start = code
    .split('\n')
    .slice(0, line - 1)
    .join('\n').length;
  let depth = 0;
  for (const { 0: brace, index } of code.slice(start).matchAll(BRACE)) {
    depth += brace === '{' ? 1 : -1;
    if (depth === 0) {
      return code.slice(start, start + index);
    }
  }
  return code.slice(start);
}

function isNamedBesideItself({ simpleName, source, type }: Declaration): boolean {
  if (source.types.length < 2) {
    return false;
  }
  const code = blankLiterals(source.text);
  function mentions(text: string): number {
    return wordsIn(text).filter((word) => word === simpleName).length;
  }
  return mentions(code) > mentions(ownText(code, type.line));
}

function textsNaming(files: Named['files'], simpleName: string): ProjectText[] {
  return [...files].flatMap(([word, texts]) => (word === simpleName ? texts : []));
}

function isNamedIn(
  { files, spelled, packages, prefixes }: Named,
  declaration: Declaration,
): boolean {
  const { className, packageName, simpleName, source } = declaration;
  return (
    spelled.has(simpleName) ||
    packages.has(packageName) ||
    prefixes.some((prefix) => `${packageName}.`.startsWith(prefix)) ||
    isNamedElsewhere(textsNaming(files, simpleName), { file: source.file, className }) ||
    isNamedBesideItself(declaration)
  );
}

export function unnamed(
  declarations: readonly Declaration[],
  { projectRoot, texts }: { readonly projectRoot: string; readonly texts: readonly ProjectText[] },
): Declaration[] {
  const named = namedIn(
    texts.filter(({ file }) => !isOwnFile(file)),
    new Set(declarations.map(({ simpleName }) => simpleName)),
  );
  return withoutOtherFiles(
    projectRoot,
    declarations.filter((declaration) => !isNamedIn(named, declaration)),
  );
}
