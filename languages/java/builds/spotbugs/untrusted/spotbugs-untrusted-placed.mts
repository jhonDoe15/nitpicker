import type { Placed } from '../typed/placement.mts';

const WARNING = 'warning';
const LEVELS = { 1: WARNING, 2: WARNING };

export const UNTRUSTED_INPUT_PATTERNS: readonly string[] = ['OBJECT_DESERIALIZATION'];

export const UNTRUSTED_INPUT_PLACED: Readonly<Record<string, Placed>> = {
  OBJECT_DESERIALIZATION: { text: 'Object deserialization is used in {1}', levels: LEVELS },
};
