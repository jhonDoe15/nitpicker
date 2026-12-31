import type { Placed } from '../typed/placement.mts';

const ERROR = 'error';
const NOTE = 'note';

export const EQUALS_PATTERNS: readonly string[] = [
  'EQ_OVERRIDING_EQUALS_NOT_SYMMETRIC',
  'EQ_ALWAYS_TRUE',
  'EQ_ALWAYS_FALSE',
  'EQ_COMPARING_CLASS_NAMES',
  'EQ_UNUSUAL',
  'EQ_GETCLASS_AND_CLASS_CONSTANT',
];

export const EQUALS_PLACED: Readonly<Record<string, Placed>> = {
  EQ_OVERRIDING_EQUALS_NOT_SYMMETRIC: {
    text: 'equals method overrides equals in superclass and may not be symmetric',
    levels: { 2: ERROR },
  },
  EQ_ALWAYS_TRUE: {
    text: 'equals method always returns true',
    levels: { 1: ERROR },
  },
  EQ_ALWAYS_FALSE: {
    text: 'equals method always returns false',
    levels: { 1: ERROR },
  },
  EQ_COMPARING_CLASS_NAMES: {
    text: 'equals method compares class names rather than class objects',
    levels: { 2: ERROR },
  },
  EQ_UNUSUAL: {
    text: 'Unusual equals method',
    levels: { 2: NOTE },
  },
  EQ_GETCLASS_AND_CLASS_CONSTANT: {
    text: 'equals method fails for subtypes',
    levels: { 2: NOTE },
  },
};

export const EQUALS_DETECTORS: Readonly<Record<string, readonly string[]>> = {
  OverridingEqualsNotSymmetrical: EQUALS_PATTERNS,
};
