import type { Placed } from '../typed/placement.mts';

const ERROR = 'error';
const NOTE = 'note';
const SHOWN = 'shown';

export const EQUALS_CALL_PATTERNS: readonly string[] = [
  'EC_UNRELATED_TYPES',
  'EC_UNRELATED_CLASS_AND_INTERFACE',
  'EC_UNRELATED_INTERFACES',
  'EC_ARRAY_AND_NONARRAY',
  'EC_BAD_ARRAY_COMPARE',
  'EC_INCOMPATIBLE_ARRAY_COMPARE',
];

export const COLLECTION_PATTERNS: readonly string[] = [
  'GC_UNRELATED_TYPES',
  'DMI_COLLECTIONS_SHOULD_NOT_CONTAIN_THEMSELVES',
  'DMI_USING_REMOVEALL_TO_CLEAR_COLLECTION',
  'DMI_VACUOUS_SELF_COLLECTION_CALL',
];

export const EQUALS_CALL_PLACED: Readonly<Record<string, Placed>> = {
  EC_UNRELATED_TYPES: {
    text: 'Call to equals() comparing different types',
    levels: { 1: ERROR, 2: ERROR },
    placement: SHOWN,
  },
  EC_UNRELATED_CLASS_AND_INTERFACE: {
    text: 'Call to equals() comparing unrelated class and interface',
    levels: { 1: ERROR, 2: ERROR },
    placement: SHOWN,
  },
  EC_UNRELATED_INTERFACES: {
    text: 'Call to equals() comparing different interface types',
    levels: { 2: ERROR },
    placement: SHOWN,
  },
  EC_ARRAY_AND_NONARRAY: {
    text: 'equals() used to compare array and nonarray',
    levels: { 1: ERROR },
    placement: SHOWN,
  },
  EC_BAD_ARRAY_COMPARE: {
    text: 'Invocation of equals() on an array, which is equivalent to ==',
    levels: { 2: ERROR },
    placement: SHOWN,
  },
  EC_INCOMPATIBLE_ARRAY_COMPARE: {
    text: 'equals(...) used to compare incompatible arrays',
    levels: { 2: ERROR },
    placement: SHOWN,
  },
  GC_UNRELATED_TYPES: {
    text: 'No relationship between generic parameter and method argument',
    levels: { 1: ERROR, 2: ERROR },
    placement: SHOWN,
  },
  DMI_COLLECTIONS_SHOULD_NOT_CONTAIN_THEMSELVES: {
    text: 'Collections should not contain themselves',
    levels: { 1: ERROR },
    placement: SHOWN,
  },
  DMI_USING_REMOVEALL_TO_CLEAR_COLLECTION: {
    text: "Don't use removeAll to clear a collection",
    levels: { 2: NOTE },
    placement: SHOWN,
  },
  DMI_VACUOUS_SELF_COLLECTION_CALL: {
    text: 'Vacuous call to collections',
    levels: { 2: ERROR },
    placement: SHOWN,
  },
};
