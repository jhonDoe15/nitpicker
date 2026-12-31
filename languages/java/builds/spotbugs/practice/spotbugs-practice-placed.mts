import type { Placed } from '../typed/placement.mts';

const NOTE = 'note';
const WARNING = 'warning';

export const PRACTICE_PATTERNS: readonly string[] = [
  'AA_ASSERTION_OF_ARGUMENTS',
  'ASE_ASSERTION_WITH_SIDE_EFFECT',
  'ASE_ASSERTION_WITH_SIDE_EFFECT_METHOD',
  'CI_CONFUSED_INHERITANCE',
  'UI_INHERITANCE_UNSAFE_GETRESOURCE',
  'DM_NUMBER_CTOR',
];

export const PRACTICE_PLACED: Readonly<Record<string, Placed>> = {
  AA_ASSERTION_OF_ARGUMENTS: {
    text: 'Assertion is used to validate an argument of a public method',
    levels: { 3: NOTE },
  },
  ASE_ASSERTION_WITH_SIDE_EFFECT: {
    text: 'Expression in assertion may produce a side effect',
    levels: { 3: WARNING },
  },
  ASE_ASSERTION_WITH_SIDE_EFFECT_METHOD: {
    text: 'Method invoked in assertion may produce a side effect',
    levels: { 3: WARNING },
  },
  CI_CONFUSED_INHERITANCE: {
    text: 'Class is final but declares protected field',
    levels: { 3: NOTE },
  },
  UI_INHERITANCE_UNSAFE_GETRESOURCE: {
    text: 'Usage of GetResource may be unsafe if class is extended',
    levels: { 1: WARNING, 2: NOTE, 3: NOTE },
  },
  DM_NUMBER_CTOR: {
    text: 'Method invokes inefficient Number constructor; use static valueOf instead',
    levels: { 2: NOTE },
  },
};

export const PRACTICE_DETECTORS: Readonly<Record<string, readonly string[]>> = {
  FindArgumentAssertions: ['AA_ASSERTION_OF_ARGUMENTS'],
  FindAssertionsWithSideEffects: [
    'ASE_ASSERTION_WITH_SIDE_EFFECT',
    'ASE_ASSERTION_WITH_SIDE_EFFECT_METHOD',
  ],
  ConfusedInheritance: ['CI_CONFUSED_INHERITANCE'],
  InheritanceUnsafeGetResource: ['UI_INHERITANCE_UNSAFE_GETRESOURCE'],
  NumberConstructor: ['DM_NUMBER_CTOR', 'DM_FP_NUMBER_CTOR'],
};
