import type { Placed } from '../typed/placement.mts';

const NOTE = 'note';
const SHOWN = 'shown';

export const FORMAT_NEWLINE = 'VA_FORMAT_STRING_USES_NEWLINE';
export const RETURN_DETECTORS: Readonly<Record<string, readonly string[]>> = {
  FormatStringChecker: [FORMAT_NEWLINE],
};

export const RETURNS_PLACED: Readonly<Record<string, Placed>> = {
  VA_FORMAT_STRING_USES_NEWLINE: {
    text: 'Format string should use %n rather than \\n',
    levels: { 2: NOTE },
    placement: SHOWN,
  },
};
