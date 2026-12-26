import { isCompositionRootFile } from '../rules/boundaries/composition/composition-root-files.mts';
import type { FileFacts } from './typed/rule-facts.mts';

export function kebab(word: string): string {
  return word.replaceAll(/[A-Z]/gu, (upper) => `-${upper.toLowerCase()}`);
}

export function testRootOf(options: readonly unknown[]): string {
  const root: unknown = Reflect.get(Object(options[0]), 'testRoot');
  return typeof root === 'string' ? root : 'test';
}

function optionText(options: readonly unknown[], name: string): string {
  return String(Reflect.get(Object(options[0]), name) ?? '');
}

export function optionFacts(...names: readonly string[]): FileFacts {
  return (_filename, options) =>
    Object.fromEntries(names.map((name) => [kebab(name), optionText(options, name)]));
}

export function jsonFacts(...names: readonly string[]): FileFacts {
  return (_filename, options) =>
    Object.fromEntries(
      names.map((name) => [
        kebab(name),
        JSON.stringify(Reflect.get(Object(options[0]), name) ?? []),
      ]),
    );
}

export function compositionRootFacts(
  filename: string,
  options: readonly unknown[],
): Record<string, string> {
  return { 'composition-root': String(isCompositionRootFile({ filename, options })) };
}
