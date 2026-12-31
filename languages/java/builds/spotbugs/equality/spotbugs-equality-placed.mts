import {
  COLLECTION_PATTERNS,
  EQUALS_CALL_PATTERNS,
  EQUALS_CALL_PLACED,
} from './spotbugs-calls-placed.mts';
import {
  COVARIANT_PATTERNS,
  COVARIANT_PLACED,
  HIDDEN_MISMATCHES,
  UNHASHABLE_PATTERNS,
} from './spotbugs-covariant-placed.mts';
import { EQUALS_DETECTORS, EQUALS_PLACED } from './spotbugs-equals-placed.mts';
import type { Placed } from '../typed/placement.mts';

const NOTE = 'note';
const ERROR = 'error';
const WARNING = 'warning';
const SHOWN = 'shown';

export const REFERENCE_PATTERNS: readonly string[] = [
  'ES_COMPARING_STRINGS_WITH_EQ',
  'ES_COMPARING_PARAMETER_STRING_WITH_EQ',
  'EC_NULL_ARG',
  'RC_REF_COMPARISON',
  'RC_REF_COMPARISON_BAD_PRACTICE',
  'EC_UNRELATED_TYPES_USING_POINTER_EQUALITY',
];

export const COMPARATOR_PATTERNS: readonly string[] = [
  'SE_COMPARATOR_SHOULD_BE_SERIALIZABLE',
  'CO_COMPARETO_INCORRECT_FLOATING',
  'CO_COMPARETO_RESULTS_MIN_VALUE',
  'EQ_CHECK_FOR_OPERAND_NOT_COMPATIBLE_WITH_THIS',
];

export const HASHCODE_PATTERNS: readonly string[] = [
  'HE_EQUALS_USE_HASHCODE',
  'HE_EQUALS_NO_HASHCODE',
  'HE_INHERITS_EQUALS_USE_HASHCODE',
];

export const COMPARATOR_DETECTORS: Readonly<Record<string, readonly string[]>> = {
  ComparatorIdiom: ['SE_COMPARATOR_SHOULD_BE_SERIALIZABLE'],
  FindComparatorProblems: ['CO_COMPARETO_INCORRECT_FLOATING', 'CO_COMPARETO_RESULTS_MIN_VALUE'],
  EqualsOperandShouldHaveClassCompatibleWithThis: ['EQ_CHECK_FOR_OPERAND_NOT_COMPATIBLE_WITH_THIS'],
  FindRefComparison: [
    ...REFERENCE_PATTERNS,
    'RC_REF_COMPARISON_BAD_PRACTICE_BOOLEAN',
    ...EQUALS_CALL_PATTERNS,
    'DMI_DOH',
  ],
  FindHEmismatch: [
    ...HASHCODE_PATTERNS,
    ...COVARIANT_PATTERNS,
    ...UNHASHABLE_PATTERNS,
    'EQ_DOESNT_OVERRIDE_EQUALS',
    'EQ_COMPARETO_USE_OBJECT_EQUALS',
    ...HIDDEN_MISMATCHES,
  ],
  FindUnrelatedTypesInGenericContainer: [
    ...COLLECTION_PATTERNS,
    'GC_UNCHECKED_TYPE_IN_GENERIC_CALL',
  ],
  ...EQUALS_DETECTORS,
};

export const EQUALITY_PLACED: Readonly<Record<string, Placed>> = {
  ...EQUALS_PLACED,
  ...EQUALS_CALL_PLACED,
  ...COVARIANT_PLACED,
  EQ_COMPARETO_USE_OBJECT_EQUALS: {
    text: 'Class defines compareTo(...) and uses Object.equals()',
    levels: { 2: NOTE },
  },
  SE_COMPARATOR_SHOULD_BE_SERIALIZABLE: {
    text: "Comparator doesn't implement Serializable",
    levels: { 2: NOTE },
  },
  CO_COMPARETO_INCORRECT_FLOATING: {
    text: 'compareTo()/compare() incorrectly handles float or double value',
    levels: { 2: NOTE },
    placement: 'shown',
  },
  CO_COMPARETO_RESULTS_MIN_VALUE: {
    text: 'compareTo()/compare() returns Integer.MIN_VALUE',
    levels: { 2: NOTE },
  },
  EQ_CHECK_FOR_OPERAND_NOT_COMPATIBLE_WITH_THIS: {
    text: 'Equals checks for incompatible operand',
    levels: { 1: WARNING, 2: NOTE },
  },
  ES_COMPARING_STRINGS_WITH_EQ: {
    text: 'Comparison of String objects using == or !=',
    levels: { 1: ERROR, 2: WARNING },
    placement: SHOWN,
  },
  ES_COMPARING_PARAMETER_STRING_WITH_EQ: {
    text: 'Comparison of String parameter using == or !=',
    levels: { 1: WARNING, 2: NOTE },
    placement: SHOWN,
  },
  EC_NULL_ARG: {
    text: 'Call to equals(null)',
    levels: { 2: ERROR },
    placement: SHOWN,
  },
  RC_REF_COMPARISON: {
    text: 'Suspicious reference comparison',
    levels: { 1: ERROR },
    placement: SHOWN,
  },
  RC_REF_COMPARISON_BAD_PRACTICE: {
    text: 'Suspicious reference comparison to constant',
    levels: { 2: NOTE },
    placement: SHOWN,
  },
  EC_UNRELATED_TYPES_USING_POINTER_EQUALITY: {
    text: 'Using pointer equality to compare different types',
    levels: { 1: ERROR, 2: ERROR },
    placement: SHOWN,
  },
  HE_EQUALS_USE_HASHCODE: {
    text: 'Class defines equals() and uses Object.hashCode()',
    levels: { 1: 'warning', 2: NOTE },
  },
  HE_EQUALS_NO_HASHCODE: {
    text: 'Class defines equals() but not hashCode()',
    levels: { 2: NOTE },
  },
  HE_INHERITS_EQUALS_USE_HASHCODE: {
    text: 'Class inherits equals() and uses Object.hashCode()',
    levels: { 2: NOTE },
  },
};
