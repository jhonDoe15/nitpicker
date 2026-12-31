import type { Placed } from '../typed/placement.mts';

const ERROR = 'error';
const NOTE = 'note';
const WARNING = 'warning';

export const PUZZLER_PATTERNS: readonly string[] = [
  'IM_BAD_CHECK_FOR_ODD',
  'IM_AVERAGE_COMPUTATION_COULD_OVERFLOW',
  'ICAST_QUESTIONABLE_UNSIGNED_RIGHT_SHIFT',
  'BSHIFT_WRONG_ADD_PRIORITY',
  'RV_NEGATING_RESULT_OF_COMPARETO',
  'RV_CHECK_COMPARETO_FOR_SPECIFIC_RETURN_VALUE',
  'DLS_OVERWRITTEN_INCREMENT',
  'DMI_BAD_MONTH',
];

export const PUZZLER_PLACED: Readonly<Record<string, Placed>> = {
  IM_BAD_CHECK_FOR_ODD: {
    text: "Check for oddness that won't work for negative numbers",
    levels: { 2: WARNING },
  },
  IM_AVERAGE_COMPUTATION_COULD_OVERFLOW: {
    text: 'Computation of average could overflow',
    levels: { 2: NOTE },
  },
  ICAST_QUESTIONABLE_UNSIGNED_RIGHT_SHIFT: {
    text: 'Unsigned right shift cast to short/byte',
    levels: { 2: NOTE },
  },
  BSHIFT_WRONG_ADD_PRIORITY: {
    text: 'Possible bad parsing of shift operation',
    levels: { 1: WARNING, 2: WARNING },
  },
  RV_NEGATING_RESULT_OF_COMPARETO: {
    text: 'Negating the result of compareTo()/compare()',
    levels: { 2: NOTE },
  },
  RV_CHECK_COMPARETO_FOR_SPECIFIC_RETURN_VALUE: {
    text: 'Code checks for specific values returned by compareTo',
    levels: { 2: ERROR },
  },
  DLS_OVERWRITTEN_INCREMENT: {
    text: 'Overwritten increment',
    levels: { 1: ERROR },
  },
  DMI_BAD_MONTH: {
    text: 'Bad constant value for month',
    levels: { 1: ERROR, 2: ERROR },
  },
};
