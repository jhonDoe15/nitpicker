import type { Placed } from '../typed/placement.mts';

const NOTE = 'note';

export const THROWS_PATTERNS: readonly string[] = [
  'THROWS_METHOD_THROWS_CLAUSE_BASIC_EXCEPTION',
  'THROWS_METHOD_THROWS_CLAUSE_THROWABLE',
  'THROWS_METHOD_THROWS_RUNTIMEEXCEPTION',
];
export const ZERO_LENGTH_ARRAYS = 'PZLA_PREFER_ZERO_LENGTH_ARRAYS';
export const INNER_SHOULD_BE_STATIC = 'SIC_INNER_SHOULD_BE_STATIC';
export const REDUNDANT_INTERFACES = 'RI_REDUNDANT_INTERFACES';
export const DATE_FORMAT_FLAGS = 'FS_BAD_DATE_FORMAT_FLAG_COMBO';

export const DECLARED_PATTERNS: readonly string[] = [
  ...THROWS_PATTERNS,
  ZERO_LENGTH_ARRAYS,
  INNER_SHOULD_BE_STATIC,
  REDUNDANT_INTERFACES,
  DATE_FORMAT_FLAGS,
];

export const DECLARED_DETECTORS: Readonly<Record<string, readonly string[]>> = {
  ThrowingExceptions: THROWS_PATTERNS,
  PreferZeroLengthArrays: [ZERO_LENGTH_ARRAYS],
  RedundantInterfaces: [REDUNDANT_INTERFACES],
  DateFormatStringChecker: [DATE_FORMAT_FLAGS],
};

export const DECLARED_PLACED: Readonly<Record<string, Placed>> = {
  THROWS_METHOD_THROWS_CLAUSE_BASIC_EXCEPTION: {
    text: 'Method lists Exception in its throws clause, but it could be more specific.',
    levels: { 3: NOTE },
  },
  THROWS_METHOD_THROWS_CLAUSE_THROWABLE: {
    text: 'Method lists Throwable in its throws clause, but it could be more specific.',
    levels: { 3: NOTE },
  },
  THROWS_METHOD_THROWS_RUNTIMEEXCEPTION: {
    text: 'Method intentionally throws RuntimeException.',
    levels: { 3: NOTE },
  },
  PZLA_PREFER_ZERO_LENGTH_ARRAYS: {
    text: 'Consider returning a zero length array rather than null',
    levels: { 3: NOTE },
  },
  SIC_INNER_SHOULD_BE_STATIC: { text: 'Should be a static inner class', levels: { 2: NOTE } },
  RI_REDUNDANT_INTERFACES: {
    text: 'Class implements same interface as superclass',
    levels: { 3: NOTE },
  },
  FS_BAD_DATE_FORMAT_FLAG_COMBO: {
    text: 'Date-format strings may lead to unexpected behavior',
    levels: { 2: NOTE },
    placement: 'shown',
  },
};
