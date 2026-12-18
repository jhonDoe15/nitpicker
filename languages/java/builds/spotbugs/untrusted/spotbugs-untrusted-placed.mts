import type { Placed } from '../typed/placement.mts';

const WARNING = 'warning';
const LEVELS = { 1: WARNING, 2: WARNING };

export const UNTRUSTED_INPUT_PATTERNS: readonly string[] = [
  'OBJECT_DESERIALIZATION',
  'REDOS',
  'SAML_IGNORE_COMMENTS',
];

export const UNTRUSTED_INPUT_PLACED: Readonly<Record<string, Placed>> = {
  OBJECT_DESERIALIZATION: { text: 'Object deserialization is used in {1}', levels: LEVELS },
  REDOS: { text: 'Regex DOS (ReDOS)', levels: { ...LEVELS, 3: 'note' } },
  SAML_IGNORE_COMMENTS: {
    text: 'Ignoring XML comments in SAML may lead to authentication bypass',
    levels: LEVELS,
  },
};
