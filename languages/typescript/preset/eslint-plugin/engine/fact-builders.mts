import type { FileFacts } from './engine-rule-types.mts';

export function kebab(word: string): string {
  return word.replaceAll(/[A-Z]/gu, (upper) => `-${upper.toLowerCase()}`);
}

export function testRootOf(options: readonly unknown[]): string {
  const root: unknown = Reflect.get(Object(options[0]), 'testRoot');
  return typeof root === 'string' ? root : 'test';
}

export function optionFacts(...names: readonly string[]): FileFacts {
  const text = (options: readonly unknown[], name: string): string =>
    String(Reflect.get(Object(options[0]), name) ?? '');
  return (_filename, options) =>
    Object.fromEntries(names.map((name) => [kebab(name), text(options, name)]));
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
