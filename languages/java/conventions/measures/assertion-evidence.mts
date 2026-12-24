import { readFileSync } from 'node:fs';
import path from 'node:path';
import { GRADLE_DIRECTORY } from '../../catalog/java-build.mts';
import { hasAssertion, isHelperName, terminalCall } from '../../source/assertions.mts';
import { definedFunctions, testMethods } from '../../source/test-methods.mts';
import { isTestSource } from './java-imports.mts';
import { required } from '../../../../shared/logic/typed/term-parts.mts';

const EXTRA_NAMES = /name="extraAssertMethodNames"\s+value="([^"]*)"/;
const THROWS = /\bthrow\b/;

export function nitpickerAssertionNames(): string[] {
  const ruleset = readFileSync(path.join(GRADLE_DIRECTORY, 'pmd-ruleset.xml'), 'utf8');
  const names = required(
    EXTRA_NAMES.exec(ruleset)?.[1],
    'extraAssertMethodNames in the PMD ruleset',
  );
  return names.split(',').filter(Boolean);
}

function usedAtTheEnd(text: string, language: string, extra: string[]): string[] {
  return testMethods(text, language)
    .filter(({ body }) => !hasAssertion({ body, language, extra }))
    .map(({ body }) => terminalCall(body, language))
    .filter((name): name is string => name !== undefined && isHelperName(name));
}

function definedAssertions(text: string, language: string, extra: string[]): string[] {
  return definedFunctions(text, language)
    .filter(({ body }) => hasAssertion({ body, language, extra }) || THROWS.test(body))
    .map(({ name }) => name);
}

export function assertionEvidence(text: string, file: string, language: string): string[] {
  const extra = language === 'kotlin' ? [] : nitpickerAssertionNames();
  const used = isTestSource(file) ? usedAtTheEnd(text, language, extra) : [];
  return [
    ...new Set(used.map((name) => `use:${name}`)),
    ...new Set(definedAssertions(text, language, extra).map((name) => `def:${name}`)),
  ];
}
