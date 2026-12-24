import path from 'node:path';
import { firstGroups } from '../../../../../shared/lists/match-pairs.mts';
import { LITERAL } from '../needless-public/outside-names.mts';
import type { ProjectText } from '../project-texts.mts';
import type { Declaration } from '../whole-build/whole-build.mts';

const LOADERS = [
  String.raw`\w*Class\w*\s*\.\s*forName`,
  'loadClass',
  String.raw`ClassUtils?\s*\.\s*(?:getClass|resolveClassName)`,
];
const PARAMETER = String.raw`(?:String|final|Class<\?>)\s|\w+\s+\w`;
const LOADED_BY_NAME = new RegExp(
  String.raw`\b(?:${LOADERS.join('|')})\s*\(\s*(?!"|${PARAMETER})[^)]`,
  'u',
);
const LOADED_BY_JSON =
  /\bId\s*\.\s*(?:MINIMAL_)?CLASS\b|\b(?:activate|enable)DefaultTyping\s*\(|@class\b/u;
const FILTERED_SCAN =
  /\binclude-?filters?\b|\baddIncludeFilter\b(?!\s*\(\s*new\s+AnnotationTypeFilter\b)/iu;
const CLASS_FILE_PATTERN = /"[^"\n]*\*\.class"/u;
const PACKAGE_SCAN = /\bgetTopLevelClasses(?:Recursive)?\b/u;
const COMPUTED_SCAN =
  /\b(?:getSubTypesOf|getSubclasses|getClassesImplementing)\s*\((?!\s*[\w$.]+\.class\b)/u;
const LOADS = [LOADED_BY_NAME, LOADED_BY_JSON, COMPUTED_SCAN];
const SPRING_DATA = 'org.springframework.data.';
const IMPLEMENTATION = /Impl$/u;
const THROWN = /(?:Exception|Error|Throwable)$/u;
const BEANS_FILE = 'beans.xml';
const NAMED_BEANS_ONLY = /bean-discovery-mode\s*=\s*["'](?:annotated|none)["']/u;

function isCode({ code }: ProjectText): boolean {
  return code !== undefined;
}

export function findsEveryClass(texts: readonly ProjectText[]): boolean {
  return texts.some(
    (text) =>
      FILTERED_SCAN.test(text.named) ||
      (isCode(text) && CLASS_FILE_PATTERN.test(text.named)) ||
      (path.basename(text.file) === BEANS_FILE && !NAMED_BEANS_ONLY.test(text.named)),
  );
}

function scannedPackages(texts: readonly ProjectText[]): ReadonlySet<string> {
  return new Set(
    texts
      .filter((text) => isCode(text) && PACKAGE_SCAN.test(text.named))
      .flatMap(({ named }) => firstGroups(named, LITERAL)),
  );
}

function isInside(packages: ReadonlySet<string>, packageName: string): boolean {
  return [...packages].some(
    (scanned) => scanned !== '' && `${packageName}.`.startsWith(`${scanned}.`),
  );
}

function implementsFragment(
  { simpleName, type }: Declaration,
  declared: ReadonlySet<string>,
): boolean {
  return (
    type.supertypes.some((supertype) => simpleName.startsWith(supertype)) ||
    (IMPLEMENTATION.test(simpleName) && declared.has(simpleName.replace(IMPLEMENTATION, '')))
  );
}

export function foundWithoutName(
  texts: readonly ProjectText[],
  declarations: readonly Declaration[],
): (declaration: Declaration) => boolean {
  const codes = texts.filter(isCode);
  const loads = codes.some(({ named }) => LOADS.some((load) => load.test(named)));
  const usesSpringData = codes.some(({ named }) => named.includes(SPRING_DATA));
  const declared = new Set(declarations.map(({ simpleName }) => simpleName));
  const packages = scannedPackages(texts);
  return (declaration) =>
    (loads && declaration.type.supertypes.some((supertype) => !THROWN.test(supertype))) ||
    (usesSpringData && implementsFragment(declaration, declared)) ||
    isInside(packages, declaration.packageName);
}
