import { fieldOf, fieldsOf } from '../../../../../shared/values/readers.mts';
import { depthFirst } from '../../../../../shared/traversal.mts';
import { entryTargets } from './entry-targets.mts';

const DECLARATION = /\.d\.[cm]?ts$/u;

function runtimeChildren(value: unknown): unknown[] {
  return Object.entries(fieldsOf(value))
    .filter(([condition]) => condition !== 'types' && !condition.startsWith('types@'))
    .map(([, target]) => target);
}

function patternTarget(exported: unknown, key: string): { target: unknown; matched: string } {
  const exact = fieldOf(exported, key);
  if (exact !== undefined) {
    return { target: exact, matched: '' };
  }
  const found = Object.keys(fieldsOf(exported))
    .map((pattern) => ({ pattern, parts: pattern.split('*') }))
    .filter(({ pattern, parts: [before = '', after] }) => {
      const fits = key.length >= pattern.length && key.startsWith(before);
      return after !== undefined && fits && key.endsWith(after);
    })
    .reduce<{ pattern: string; parts: string[] } | undefined>(
      (best, next) =>
        best === undefined || next.pattern.indexOf('*') > best.pattern.indexOf('*') ? next : best,
      undefined,
    );
  if (found === undefined) {
    return { target: undefined, matched: '' };
  }
  const [before = '', after = ''] = found.parts;
  const matched = key.slice(before.length, key.length - after.length);
  return { target: fieldOf(exported, found.pattern), matched };
}

export function runtimeTargets(
  fields: Readonly<Record<string, unknown>>,
  subpath: string,
): string[] {
  const exported = fields['exports'];
  if (exported === undefined || exported === null) {
    return entryTargets({ ...fields, types: undefined, typings: undefined }, subpath).filter(
      (file) => !DECLARATION.test(file),
    );
  }
  const key = subpath === '' ? '.' : `./${subpath}`;
  const hasKeys =
    typeof exported === 'object' && Object.keys(exported).some((name) => name.startsWith('.'));
  const { target, matched } = hasKeys
    ? patternTarget(exported, key)
    : { target: subpath === '' ? exported : undefined, matched: '' };
  return [...depthFirst(target, runtimeChildren)]
    .filter((file): file is string => typeof file === 'string')
    .filter((file) => file.startsWith('./') && !DECLARATION.test(file))
    .map((file) => file.replaceAll('*', () => matched));
}
