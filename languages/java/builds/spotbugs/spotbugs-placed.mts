import type { Placed } from './typed/placement.mts';
import { CAST_PLACED } from './casts/spotbugs-casts-placed.mts';
import { COOKIE_PLACED } from './cookies/spotbugs-cookies-placed.mts';
import { CRYPTO_PLACED } from './crypto/spotbugs-crypto-placed.mts';
import { EQUALITY_PLACED } from './equality/spotbugs-equality-placed.mts';
import { DUMB_PLACED } from './spotbugs-dumb-placed.mts';
import { RESOURCE_PLACED } from './resources/spotbugs-resources-placed.mts';
import { RETURNS_PLACED } from './returns/spotbugs-returns-placed.mts';
import { TAIL_PLACED } from './tail/spotbugs-tail-placed.mts';
import { DECLARED_PLACED } from './declared/spotbugs-declared-placed.mts';
import { TAINT_PLACED } from './taint/spotbugs-taint-placed.mts';
import { THREADS_PLACED } from './threads/spotbugs-threads-placed.mts';
import { EQUALS_CALL_PLACED } from './equality/spotbugs-calls-placed.mts';
import { COVARIANT_PLACED } from './equality/spotbugs-covariant-placed.mts';
import { HANDLED_PLACED } from './handled/spotbugs-handled-placed.mts';
import { EQUALS_PLACED } from './equality/spotbugs-equals-placed.mts';
import { PUZZLER_PLACED } from './puzzlers/spotbugs-puzzlers-placed.mts';
import { STATIC_PLACED } from './statics/spotbugs-statics-placed.mts';
import { PRACTICE_PLACED } from './practice/spotbugs-practice-placed.mts';
import { TLS_PLACED } from './tls/spotbugs-tls-placed.mts';
import { VALUES_PLACED } from './values/spotbugs-values-placed.mts';
import { FIELD_PLACED } from './fields/spotbugs-fields-placed.mts';
import { XML_PLACED } from './xml/spotbugs-xml-placed.mts';
import { UNTRUSTED_INPUT_PLACED } from './untrusted/spotbugs-untrusted-placed.mts';

const RELATIVE = 'relative';
const SHOWN = 'shown';
const ERROR = 'error';
const WARNING = 'warning';
const NOTE = 'note';

export const HASH_COMPARISONS: readonly string[] = ['UNSAFE_HASH_EQUALS'];

export const PLACED: Readonly<Record<string, Placed>> = {
  DCN_NULLPOINTER_EXCEPTION: { text: 'NullPointerException caught', levels: { 2: NOTE } },
  NP_ALWAYS_NULL: {
    text: 'Null pointer dereference',
    levels: { 1: ERROR, 2: ERROR },
    fieldsUnderMethod: true,
  },
  NP_LOAD_OF_KNOWN_NULL_VALUE: { text: 'Load of known null value', levels: { 2: NOTE } },
  NP_NULL_ON_SOME_PATH: {
    text: 'Possible null pointer dereference',
    levels: { 1: ERROR, 2: ERROR },
    fieldsUnderMethod: true,
  },
  NP_NULL_PARAM_DEREF: {
    text: 'Method call passes null for non-null parameter',
    levels: { 1: ERROR, 2: ERROR },
    placement: SHOWN,
    fieldsUnderMethod: true,
  },
  NP_NULL_PARAM_DEREF_ALL_TARGETS_DANGEROUS: {
    text: 'Method call passes null for non-null parameter',
    levels: { 1: ERROR, 2: ERROR },
    placement: SHOWN,
    fieldsUnderMethod: true,
  },
  NP_NULL_PARAM_DEREF_NONVIRTUAL: {
    text: 'Non-virtual method call passes null for non-null parameter',
    levels: { 1: ERROR, 2: ERROR },
    placement: SHOWN,
    fieldsUnderMethod: true,
    callerFirst: true,
  },
  NP_NULL_ON_SOME_PATH_FROM_RETURN_VALUE: {
    text: 'Possible null pointer dereference due to return value of called method',
    levels: { 1: WARNING, 2: WARNING },
    placement: SHOWN,
    fieldsUnderMethod: true,
  },
  NP_PARAMETER_MUST_BE_NONNULL_BUT_MARKED_AS_NULLABLE: {
    text: 'Parameter must be non-null but is marked as nullable',
    levels: { 1: WARNING, 2: NOTE },
  },
  NP_METHOD_PARAMETER_TIGHTENS_ANNOTATION: {
    text: 'Method tightens nullness annotation on parameter',
    levels: { 1: NOTE, 2: NOTE },
  },
  NP_METHOD_RETURN_RELAXING_ANNOTATION: {
    text: 'Method relaxes nullness annotation on return value',
    levels: { 1: NOTE },
  },
  RCN_REDUNDANT_NULLCHECK_OF_NONNULL_VALUE: {
    text: 'Redundant nullcheck of value known to be non-null',
    levels: { 1: NOTE, 2: NOTE },
    placement: SHOWN,
  },
  RCN_REDUNDANT_NULLCHECK_OF_NULL_VALUE: {
    text: 'Redundant nullcheck of value known to be null',
    levels: { 2: NOTE },
  },
  RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE: {
    text: 'Nullcheck of value previously dereferenced',
    levels: { 1: ERROR, 2: WARNING },
    placement: SHOWN,
  },
  PREDICTABLE_RANDOM: {
    text: 'Predictable pseudorandom number generator',
    levels: { 2: WARNING },
  },
  PREDICTABLE_RANDOM_SCALA: {
    text: 'Predictable pseudorandom number generator (Scala)',
    levels: { 2: WARNING },
  },
  WMI_WRONG_MAP_ITERATOR: {
    text: 'Inefficient use of keySet iterator instead of entrySet iterator',
    levels: { 2: NOTE },
  },
  SF_SWITCH_FALLTHROUGH: {
    text: 'Switch statement found where one case falls through to the next case',
    levels: { 1: NOTE, 2: NOTE },
  },
  SF_DEAD_STORE_DUE_TO_SWITCH_FALLTHROUGH: {
    text: 'Dead store due to switch statement fall through',
    levels: { 1: ERROR },
  },
  SF_DEAD_STORE_DUE_TO_SWITCH_FALLTHROUGH_TO_THROW: {
    text: 'Dead store due to switch statement fall through to throw',
    levels: { 1: ERROR },
  },
  SF_SWITCH_NO_DEFAULT: {
    text: 'Switch statement found where default case is missing',
    levels: { 2: NOTE },
  },
  SING_SINGLETON_HAS_NONPRIVATE_CONSTRUCTOR: {
    text: 'Class using singleton design pattern has non-private constructor.',
    levels: { 2: ERROR },
  },
  SING_SINGLETON_IMPLEMENTS_SERIALIZABLE: {
    text: 'Class using singleton design pattern directly or indirectly implements Serializable interface.',
    levels: { 2: ERROR },
  },
  SING_SINGLETON_IMPLEMENTS_CLONEABLE: {
    text: 'Class using singleton design pattern directly implements Cloneable interface.',
    levels: { 2: ERROR },
  },
  SING_SINGLETON_INDIRECTLY_IMPLEMENTS_CLONEABLE: {
    text: 'Class using singleton design pattern indirectly implements Cloneable interface.',
    levels: { 2: ERROR },
  },
  SING_SINGLETON_IMPLEMENTS_CLONE_METHOD: {
    text: 'Class using singleton design pattern implements clone() method without being an unconditional CloneNotSupportedException-thrower.',
    levels: { 2: ERROR },
  },
  SING_SINGLETON_GETTER_NOT_SYNCHRONIZED: {
    text: 'Instance-getter method of class using singleton design pattern is not synchronized.',
    levels: { 2: ERROR },
  },
  CN_IDIOM: {
    text: 'Class implements Cloneable but does not define or use clone method',
    levels: { 2: NOTE },
  },
  CN_IDIOM_NO_SUPER_CALL: {
    text: 'clone method does not call super.clone()',
    levels: { 1: WARNING, 2: NOTE },
    classNamed: [1],
  },
  CN_IMPLEMENTS_CLONE_BUT_NOT_CLONEABLE: {
    text: "Class defines clone() but doesn't implement Cloneable",
    levels: { 1: WARNING, 2: NOTE },
  },
  SE_BAD_FIELD: {
    text: 'Non-transient non-serializable instance field in serializable class',
    levels: { 1: 'warning', 2: 'note' },
  },
  SE_NO_SERIALVERSIONID: {
    text: "Class is Serializable, but doesn't define serialVersionUID",
    levels: { 2: NOTE },
  },
  EQ_DOESNT_OVERRIDE_EQUALS: {
    text: "Class doesn't override equals in superclass",
    levels: { 2: NOTE },
    placement: 'arguments',
  },
  BC_EQUALS_METHOD_SHOULD_WORK_FOR_ALL_OBJECTS: {
    text: 'Equals method should not assume anything about the type of its argument',
    levels: { 2: NOTE },
  },
  HSM_HIDING_METHOD: {
    text: 'Method hiding should be avoided.',
    levels: { 2: ERROR },
    placement: RELATIVE,
  },
  IA_AMBIGUOUS_INVOCATION_OF_INHERITED_OR_OUTER_METHOD: {
    text: 'Potentially ambiguous invocation of either an inherited or outer method',
    levels: { 1: NOTE, 2: NOTE },
    classNamed: [1, 2],
  },
  IT_NO_SUCH_ELEMENT: {
    text: 'Iterator next() method cannot throw NoSuchElementException',
    levels: { 2: NOTE },
  },
  DM_DEFAULT_ENCODING: {
    text: 'Reliance on default encoding',
    levels: { 1: NOTE },
    placement: RELATIVE,
  },
  UCF_USELESS_CONTROL_FLOW: { text: 'Useless control flow', levels: { 2: NOTE } },
  UCF_USELESS_CONTROL_FLOW_NEXT_LINE: {
    text: 'Useless control flow to next line',
    levels: { 1: NOTE },
  },
  NP_BOOLEAN_RETURN_NULL: {
    text: 'Method with Boolean return type returns explicit null',
    levels: { 1: WARNING, 2: WARNING, 3: NOTE },
  },
  NP_EQUALS_SHOULD_HANDLE_NULL_ARGUMENT: {
    text: 'equals() method does not check for null argument',
    levels: { 1: ERROR, 2: WARNING },
  },
  DLS_DEAD_LOCAL_STORE: { text: 'Dead store to local variable', levels: { 1: NOTE, 2: NOTE } },
  DLS_DEAD_LOCAL_STORE_SHADOWS_FIELD: {
    text: 'Dead store to local variable that shadows field',
    levels: { 1: ERROR, 2: WARNING },
  },
  DLS_DEAD_LOCAL_STORE_OF_NULL: {
    text: 'Dead store of null to local variable',
    levels: { 1: NOTE },
  },
  DLS_DEAD_STORE_OF_CLASS_LITERAL: { text: 'Dead store of class literal', levels: { 2: ERROR } },
  DLS_DEAD_LOCAL_INCREMENT_IN_RETURN: {
    text: 'Useless increment in return statement',
    levels: { 1: ERROR, 2: ERROR },
  },
  IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN: {
    text: 'A parameter is dead upon entry to a method but overwritten',
    levels: { 1: ERROR, 2: ERROR },
  },
  PA_PUBLIC_PRIMITIVE_ATTRIBUTE: { text: 'Primitive field is public', levels: { 2: NOTE } },
  PA_PUBLIC_ARRAY_ATTRIBUTE: { text: 'Array-type field is public', levels: { 2: NOTE } },
  SS_SHOULD_BE_STATIC: {
    text: 'Unread field: should this field be static?',
    levels: { 2: NOTE },
  },
  RC_REF_COMPARISON_BAD_PRACTICE_BOOLEAN: {
    text: 'Suspicious reference comparison of Boolean values',
    levels: { 2: NOTE },
    placement: SHOWN,
  },
  UNSAFE_HASH_EQUALS: { text: 'Unsafe hash equals', levels: { 2: WARNING } },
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
  DMI_RANDOM_USED_ONLY_ONCE: {
    text: 'Random object created and used only once',
    levels: { 1: WARNING },
    placement: 'relative',
  },
  IC_SUPERCLASS_USES_SUBCLASS_DURING_INITIALIZATION: {
    text: 'Superclass uses subclass during initialization',
    levels: { 1: WARNING, 2: NOTE },
    classNamed: [1, 2],
  },
  BX_UNBOXING_IMMEDIATELY_REBOXED: {
    text: 'Boxed value is unboxed and then immediately reboxed',
    levels: { 2: NOTE },
    placement: SHOWN,
  },
  REC_CATCH_EXCEPTION: {
    text: 'Exception is caught when Exception is not thrown',
    levels: { 1: NOTE, 2: NOTE },
  },
  ...DUMB_PLACED,
  ...RESOURCE_PLACED,
  ...CAST_PLACED,
  ...TAIL_PLACED,
  ...DECLARED_PLACED,
  ...VALUES_PLACED,
  ...RETURNS_PLACED,
  ...CRYPTO_PLACED,
  ...TLS_PLACED,
  ...HANDLED_PLACED,
  ...PRACTICE_PLACED,
  ...PUZZLER_PLACED,
  ...STATIC_PLACED,
  ...EQUALS_PLACED,
  ...EQUALS_CALL_PLACED,
  ...COVARIANT_PLACED,
  ...COOKIE_PLACED,
  ...XML_PLACED,
  ...FIELD_PLACED,
  ...EQUALITY_PLACED,
  ...THREADS_PLACED,
  ...TAINT_PLACED,
  ...UNTRUSTED_INPUT_PLACED,
};
