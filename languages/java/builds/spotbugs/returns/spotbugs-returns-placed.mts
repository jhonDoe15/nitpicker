import type { Placed } from '../typed/placement.mts';

const ERROR = 'error';
const NOTE = 'note';
const SHOWN = 'shown';

export const FORMAT_NEWLINE = 'VA_FORMAT_STRING_USES_NEWLINE';
export const CHECKED_RETURNS: readonly string[] = [
  'RV_RETURN_VALUE_IGNORED',
  'RV_EXCEPTION_NOT_THROWN',
];

export const RETURN_DETECTORS: Readonly<Record<string, readonly string[]>> = {
  FormatStringChecker: [FORMAT_NEWLINE],
  MethodReturnCheck: [
    ...CHECKED_RETURNS,
    'RV_RETURN_VALUE_IGNORED_BAD_PRACTICE',
    'RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT',
    'RV_RETURN_VALUE_IGNORED_INFERRED',
    'UC_USELESS_VOID_METHOD',
  ],
};

export const RETURNS_PLACED: Readonly<Record<string, Placed>> = {
  VA_FORMAT_STRING_USES_NEWLINE: {
    text: 'Format string should use %n rather than \\n',
    levels: { 2: NOTE },
    placement: SHOWN,
  },
  RV_RETURN_VALUE_IGNORED: {
    text: 'Method ignores return value',
    levels: { 1: ERROR, 2: ERROR },
    placement: SHOWN,
  },
  RV_EXCEPTION_NOT_THROWN: {
    text: 'Exception created and dropped rather than thrown',
    levels: { 1: ERROR, 2: ERROR },
    placement: SHOWN,
  },
  RV_RETURN_VALUE_IGNORED_BAD_PRACTICE: {
    text: 'Method ignores exceptional return value',
    levels: { 2: NOTE },
    placement: SHOWN,
  },
  RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT: {
    text: 'Return value of method without side effect is ignored',
    levels: { 1: NOTE, 2: NOTE },
    placement: SHOWN,
  },
};
