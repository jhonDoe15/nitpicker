import { firstGroups } from '../../../../../shared/lists/match-pairs.mts';
import type { Source } from '../whole-build/whole-build.mts';
import { blankLiterals } from '../java-sources.mts';

const ANNOTATION = /@(?!interface\b)\s*([\w$]+(?:\.[\w$]+)*)/gu;
const WILDCARD = /^\s*import\s+([\w$.]+)\.\*/gmu;
const JAVA_LANG = new Set([
  'Override',
  'Deprecated',
  'SuppressWarnings',
  'FunctionalInterface',
  'SafeVarargs',
]);
const INERT_PACKAGES = [
  'lombok.',
  'java.lang.annotation.',
  'org.jspecify.annotations.',
  'org.jetbrains.annotations.',
  'jakarta.annotation.Nullable',
  'jakarta.annotation.Nonnull',
  'javax.annotation.Nullable',
  'javax.annotation.Nonnull',
  'jakarta.validation.',
  'javax.validation.',
  'com.google.common.annotations.',
  'com.google.errorprone.annotations.',
  'edu.umd.cs.findbugs.annotations.',
  'org.springframework.lang.',
  'org.springframework.beans.factory.annotation.Autowired',
  'org.springframework.beans.factory.annotation.Qualifier',
  'org.springframework.beans.factory.annotation.Value',
];

function isInert(name: string): boolean {
  return INERT_PACKAGES.some((inert) => name.startsWith(inert));
}

export function hasOnlyInertAnnotations({ text, imports }: Source): boolean {
  const code = blankLiterals(text);
  const wildcards = firstGroups(code, WILDCARD).map((name) => `${name}.`);
  function meansNothing(name: string): boolean {
    const [first = ''] = name.split('.');
    const imported = imports.find((candidate) => candidate.endsWith(`.${first}`));
    if (imported !== undefined) {
      return isInert(imported);
    }
    return (
      JAVA_LANG.has(name) || isInert(name) || (wildcards.length > 0 && wildcards.every(isInert))
    );
  }
  return firstGroups(code, ANNOTATION).every(meansNothing);
}
