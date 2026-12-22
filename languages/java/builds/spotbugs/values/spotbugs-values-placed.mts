import type { Placed } from '../typed/placement.mts';

const ERROR = 'error';
const WARNING = 'warning';
const NOTE = 'note';
const SHOWN = 'shown';

export const VALUE_DETECTORS: Readonly<Record<string, readonly string[]>> = {
  AppendingToAnObjectOutputStream: ['IO_APPENDING_TO_OBJECT_OUTPUT_STREAM'],
  BadResultSetAccess: ['SQL_BAD_PREPARED_STATEMENT_ACCESS', 'SQL_BAD_RESULTSET_ACCESS'],
  SynchronizeOnClassLiteralNotGetClass: ['WL_USING_GETCLASS_RATHER_THAN_CLASS_LITERAL'],
  VarArgsProblems: ['VA_PRIMITIVE_ARRAY_PASSED_TO_OBJECT_VARARG'],
  OptionalReturnNull: ['NP_OPTIONAL_RETURN_NULL'],
  FindBadEndOfStreamCheck: ['EOS_BAD_END_OF_STREAM_CHECK'],
  FindBadForLoop: ['QF_QUESTIONABLE_FOR_LOOP'],
  QuestionableBooleanAssignment: ['QBA_QUESTIONABLE_BOOLEAN_ASSIGNMENT'],
  DontIgnoreResultOfPutIfAbsent: ['RV_RETURN_VALUE_OF_PUTIFABSENT_IGNORED'],
};

export const VALUES_PLACED: Readonly<Record<string, Placed>> = {
  IO_APPENDING_TO_OBJECT_OUTPUT_STREAM: {
    text: 'Doomed attempt to append to an object output stream',
    levels: { 1: ERROR },
  },
  SQL_BAD_PREPARED_STATEMENT_ACCESS: {
    text: 'Method attempts to access a prepared statement parameter with index 0',
    levels: { 1: ERROR, 2: ERROR },
  },
  SQL_BAD_RESULTSET_ACCESS: {
    text: 'Method attempts to access a result set field with index 0',
    levels: { 1: ERROR, 2: ERROR },
  },
  SR_NOT_CHECKED: {
    text: 'Method ignores results of InputStream.skip()',
    levels: { 1: WARNING, 2: NOTE },
    placement: SHOWN,
  },
  RR_NOT_CHECKED: {
    text: 'Method ignores results of InputStream.read()',
    levels: { 1: WARNING, 2: NOTE },
    placement: SHOWN,
  },
  UR_UNINIT_READ: {
    text: 'Uninitialized read of field in constructor',
    levels: { 1: ERROR, 2: ERROR },
  },
  HARD_CODE_PASSWORD: {
    text: 'Hard coded password',
    levels: { 1: WARNING, 2: WARNING },
    placement: SHOWN,
  },
  UC_USELESS_CONDITION: {
    text: 'Condition has no effect',
    levels: { 1: WARNING, 2: NOTE },
  },
  UC_USELESS_CONDITION_TYPE: {
    text: 'Condition has no effect due to the variable type',
    levels: { 1: WARNING, 2: NOTE },
  },
  HARD_CODE_KEY: {
    text: 'Hard coded key',
    levels: { 1: WARNING, 2: WARNING },
    placement: SHOWN,
  },
  WL_USING_GETCLASS_RATHER_THAN_CLASS_LITERAL: {
    text: 'Synchronization on getClass rather than class literal',
    levels: { 1: WARNING, 2: WARNING },
  },
  VA_PRIMITIVE_ARRAY_PASSED_TO_OBJECT_VARARG: {
    text: 'Primitive array passed to function expecting a variable number of object arguments',
    levels: { 1: ERROR, 2: ERROR },
  },
  NP_OPTIONAL_RETURN_NULL: {
    text: 'Method with Optional return type returns explicit null',
    levels: { 1: ERROR },
  },
  EOS_BAD_END_OF_STREAM_CHECK: {
    text: 'Data read is converted before comparison to -1',
    levels: { 2: ERROR },
    placement: SHOWN,
  },
  QF_QUESTIONABLE_FOR_LOOP: {
    text: 'Complicated, subtle or wrong increment in for-loop',
    levels: { 2: NOTE },
  },
  QBA_QUESTIONABLE_BOOLEAN_ASSIGNMENT: {
    text: 'Method assigns boolean literal in boolean expression',
    levels: { 1: ERROR },
  },
  RV_RETURN_VALUE_OF_PUTIFABSENT_IGNORED: {
    text: 'Return value of putIfAbsent ignored, value passed to putIfAbsent reused',
    levels: { 1: ERROR, 2: WARNING },
  },
};
