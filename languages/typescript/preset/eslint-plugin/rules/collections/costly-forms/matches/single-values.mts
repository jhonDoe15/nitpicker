import type { TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../../typed/node-views.mts';

const SINGLE_VALUES: ReadonlySet<string | undefined> = new Set([
  'Effect',
  'Either',
  'Exit',
  'Layer',
  'Option',
  'Result',
  'TaskEither',
]);
const MAPPING: ReadonlySet<string | undefined> = new Set(['flatMap', 'map']);

export function mapsOneValue({ object, property }: TSESTree.MemberExpression): boolean {
  return MAPPING.has(nameOf(property)) && SINGLE_VALUES.has(nameOf(object));
}
