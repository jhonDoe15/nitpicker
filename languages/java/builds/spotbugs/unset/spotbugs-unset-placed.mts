import type { Placed } from '../typed/placement.mts';

const ERROR = 'error';
const NOTE = 'note';
const WARNING = 'warning';
const WRONG_PACKAGE = {
  text: "Method doesn't override method in superclass due to wrong package for parameter",
};

export const UNSET_PATTERNS: readonly string[] = [
  'UWF_UNWRITTEN_FIELD',
  'UWF_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD',
  'UWF_NULL_FIELD',
  'NP_UNWRITTEN_FIELD',
  'NP_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD',
];

export const NAME_PATTERNS: readonly string[] = [
  'NM_CLASS_NAMING_CONVENTION',
  'NM_WRONG_PACKAGE',
  'NM_WRONG_PACKAGE_INTENTIONAL',
  'NM_VERY_CONFUSING',
  'NM_VERY_CONFUSING_INTENTIONAL',
  'NM_LCASE_HASHCODE',
  'NM_LCASE_TOSTRING',
  'NM_BAD_EQUAL',
  'NM_METHOD_CONSTRUCTOR_CONFUSION',
];

export const START_ORDER_PATTERNS: readonly string[] = [
  'IC_INIT_CIRCULARITY',
  'SI_INSTANCE_BEFORE_FINALS_ASSIGNED',
];

const IGNORED_EXCEPTION = 'DE_MIGHT_IGNORE';
const MASKED_FIELD = 'MF_CLASS_MASKS_FIELD';

export const HIDDEN_CODE_PATTERNS: readonly string[] = [
  IGNORED_EXCEPTION,
  MASKED_FIELD,
  'DMI_ENTRY_SETS_MAY_REUSE_ENTRY_OBJECTS',
];

export const UNSET_PLACED: Readonly<Record<string, Placed>> = {
  NM_METHOD_NAMING_CONVENTION: {
    text: 'Method names should start with a lower case letter',
    levels: { 2: NOTE },
  },
  NM_FIELD_NAMING_CONVENTION: {
    text: 'Non-final field names should start with a lower case letter, final fields should be uppercase with words separated by underscores',
    levels: { 2: NOTE },
  },
  NM_CLASS_NOT_EXCEPTION: {
    text: 'Class is not derived from an Exception, even though it is named as such',
    levels: { 2: NOTE },
  },
  NM_SAME_SIMPLE_NAME_AS_SUPERCLASS: {
    text: "Class names shouldn't shadow simple name of superclass",
    levels: { 1: WARNING },
  },
  NM_SAME_SIMPLE_NAME_AS_INTERFACE: {
    text: "Class names shouldn't shadow simple name of implemented interface",
    levels: { 2: NOTE },
  },
  UWF_UNWRITTEN_FIELD: { text: 'Unwritten field', levels: { 2: WARNING } },
  UWF_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD: {
    text: 'Unwritten public or protected field',
    levels: { 2: NOTE },
  },
  UWF_NULL_FIELD: { text: 'Field only ever set to null', levels: { 1: WARNING, 2: WARNING } },
  NP_UNWRITTEN_FIELD: { text: 'Read of unwritten field', levels: { 2: ERROR } },
  NP_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD: {
    text: 'Read of unwritten public or protected field',
    levels: { 2: WARNING },
  },
  NM_CLASS_NAMING_CONVENTION: {
    text: 'Class names should start with an upper case letter',
    levels: { 2: NOTE },
  },
  NM_WRONG_PACKAGE: { ...WRONG_PACKAGE, levels: { 1: ERROR, 2: ERROR } },
  NM_WRONG_PACKAGE_INTENTIONAL: { ...WRONG_PACKAGE, levels: { 2: NOTE } },
  NM_VERY_CONFUSING: { text: 'Very confusing method names', levels: { 1: ERROR, 2: ERROR } },
  NM_VERY_CONFUSING_INTENTIONAL: {
    text: 'Very confusing method names (but perhaps intentional)',
    levels: { 2: NOTE },
  },
  NM_LCASE_HASHCODE: {
    text: 'Class defines hashcode(); should it be hashCode()?',
    levels: { 1: ERROR, 2: ERROR },
  },
  NM_LCASE_TOSTRING: {
    text: 'Class defines tostring(); should it be toString()?',
    levels: { 1: ERROR, 2: ERROR },
  },
  NM_BAD_EQUAL: {
    text: 'Class defines equal(Object); should it be equals(Object)?',
    levels: { 1: ERROR, 2: ERROR },
  },
  NM_METHOD_CONSTRUCTOR_CONFUSION: {
    text: 'Apparent method/constructor confusion',
    levels: { 1: ERROR, 2: ERROR },
  },
  IC_INIT_CIRCULARITY: { text: 'Initialization circularity', levels: { 2: NOTE } },
  SI_INSTANCE_BEFORE_FINALS_ASSIGNED: {
    text: 'Static initializer creates instance before all static final fields assigned',
    levels: { 2: NOTE },
  },
  [IGNORED_EXCEPTION]: {
    text: 'Method might ignore exception',
    levels: { 1: WARNING, 2: NOTE },
  },
  [MASKED_FIELD]: {
    text: 'Class defines field that masks a superclass field',
    levels: { 1: ERROR, 2: ERROR },
  },
  DMI_ENTRY_SETS_MAY_REUSE_ENTRY_OBJECTS: {
    text: 'Adding elements of an entry set may fail due to reuse of Entry objects',
    levels: { 1: WARNING, 2: WARNING },
  },
};

export const NAME_DETECTORS: Readonly<Record<string, readonly string[]>> = {
  Naming: [
    ...NAME_PATTERNS,
    'NM_CONFUSING',
    'NM_METHOD_NAMING_CONVENTION',
    'NM_FIELD_NAMING_CONVENTION',
    'NM_CLASS_NOT_EXCEPTION',
    'NM_SAME_SIMPLE_NAME_AS_SUPERCLASS',
    'NM_SAME_SIMPLE_NAME_AS_INTERFACE',
  ],
  InitializationChain: START_ORDER_PATTERNS,
  FindMaskedFields: [MASKED_FIELD, 'MF_METHOD_MASKS_FIELD'],
  DroppedException: [IGNORED_EXCEPTION, 'DE_MIGHT_DROP'],
};
