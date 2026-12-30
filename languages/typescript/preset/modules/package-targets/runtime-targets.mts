import { fieldOf, fieldsOf } from '../../../../../shared/values/readers.mts';
import { depthFirst } from '../../../../../shared/traversal.mts';
import { entryTargets } from './entry-targets.mts';

const DECLARATION = /\.d\.[cm]?ts$/u;

function runtimeChildren(value: unknown): unknown[] {
  return Object.entries(fieldsOf(value))
    .filter(([condition]) => condition !== 'types' && !condition.startsWith('types@'))
    .map(([, target]) => target);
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
  const target = hasKeys ? fieldOf(exported, key) : subpath === '' ? exported : undefined;
  return [...depthFirst(target, runtimeChildren)]
    .filter((file): file is string => typeof file === 'string')
    .filter((file) => file.startsWith('./') && !DECLARATION.test(file));
}
