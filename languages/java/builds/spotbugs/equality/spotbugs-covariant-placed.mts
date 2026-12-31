import type { Placed } from '../typed/placement.mts';

const ERROR = 'error';
const NOTE = 'note';
const SHOWN = 'shown';

export const COVARIANT_PATTERNS: readonly string[] = [
  'EQ_SELF_USE_OBJECT',
  'EQ_SELF_NO_OBJECT',
  'EQ_OTHER_USE_OBJECT',
  'EQ_OTHER_NO_OBJECT',
  'EQ_DONT_DEFINE_EQUALS_FOR_ENUM',
  'CO_SELF_NO_OBJECT',
];

export const UNHASHABLE_PATTERNS: readonly string[] = [
  'HE_USE_OF_UNHASHABLE_CLASS',
  'HE_SIGNATURE_DECLARES_HASHING_OF_UNHASHABLE_CLASS',
];

export const HIDDEN_MISMATCHES: readonly string[] = [
  'EQ_ABSTRACT_SELF',
  'CO_ABSTRACT_SELF',
  'HE_HASHCODE_USE_OBJECT_EQUALS',
  'HE_HASHCODE_NO_EQUALS',
];

export const COVARIANT_PLACED: Readonly<Record<string, Placed>> = {
  EQ_SELF_USE_OBJECT: {
    text: 'Covariant equals() method defined, Object.equals(Object) inherited',
    levels: { 1: ERROR, 2: ERROR },
    placement: SHOWN,
  },
  EQ_SELF_NO_OBJECT: {
    text: 'Covariant equals() method defined',
    levels: { 2: NOTE },
    placement: SHOWN,
  },
  EQ_OTHER_USE_OBJECT: {
    text: "equals() method defined that doesn't override Object.equals(Object)",
    levels: { 2: ERROR },
    placement: SHOWN,
  },
  EQ_OTHER_NO_OBJECT: {
    text: "equals() method defined that doesn't override equals(Object)",
    levels: { 2: ERROR },
    placement: SHOWN,
  },
  EQ_DONT_DEFINE_EQUALS_FOR_ENUM: {
    text: 'Covariant equals() method defined for enum',
    levels: { 1: ERROR },
    placement: SHOWN,
  },
  CO_SELF_NO_OBJECT: {
    text: 'Covariant compareTo() method defined',
    levels: { 2: NOTE },
    placement: SHOWN,
  },
  HE_USE_OF_UNHASHABLE_CLASS: {
    text: 'Use of class without a hashCode() method in a hashed data structure',
    levels: { 1: ERROR, 2: ERROR },
    placement: SHOWN,
  },
  HE_SIGNATURE_DECLARES_HASHING_OF_UNHASHABLE_CLASS: {
    text: 'Signature declares use of unhashable class in hashed construct',
    levels: { 1: ERROR },
    placement: SHOWN,
  },
};
