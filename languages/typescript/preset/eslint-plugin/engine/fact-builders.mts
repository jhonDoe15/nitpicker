import type { EngineRule, GroupSettings } from './typed/rule-facts.mts';

/** A rule whose facts the rules of other files use too, so that the engine works them out for every file. */
export const ASKS_SHARED: EngineRule = { asks: true, sharedFacts: true };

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

export function optionFacts(...names: readonly string[]): GroupSettings {
  return (options) =>
    Object.fromEntries(names.map((name) => [kebab(name), optionText(options, name)]));
}

export function jsonFacts(...names: readonly string[]): GroupSettings {
  return (options) =>
    Object.fromEntries(
      names.map((name) => [
        kebab(name),
        JSON.stringify(Reflect.get(Object(options[0]), name) ?? []),
      ]),
    );
}
