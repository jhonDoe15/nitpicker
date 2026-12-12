import type { Placed } from '../typed/placement.mts';

const WARNING = 'warning';

export const UNRELEASED_LOCK_PATTERNS: readonly string[] = [
  'UL_UNRELEASED_LOCK',
  'UL_UNRELEASED_LOCK_EXCEPTION_PATH',
  'CWO_CLOSED_WITHOUT_OPENED',
];

export const OPEN_STREAM_PATTERNS: readonly string[] = [
  'OS_OPEN_STREAM',
  'OS_OPEN_STREAM_EXCEPTION_PATH',
  'ODR_OPEN_DATABASE_RESOURCE',
  'ODR_OPEN_DATABASE_RESOURCE_EXCEPTION_PATH',
];

export const OBLIGATION_PATTERNS: readonly string[] = [
  'OBL_UNSATISFIED_OBLIGATION',
  'OBL_UNSATISFIED_OBLIGATION_EXCEPTION_EDGE',
];

export const RESOURCE_PATTERNS: readonly string[] = [
  ...UNRELEASED_LOCK_PATTERNS,
  ...OPEN_STREAM_PATTERNS,
  ...OBLIGATION_PATTERNS,
];

export const RESOURCE_PLACED: Readonly<Record<string, Placed>> = {
  UL_UNRELEASED_LOCK: {
    text: 'Method does not release lock on all paths',
    levels: { 1: WARNING, 2: WARNING },
  },
  UL_UNRELEASED_LOCK_EXCEPTION_PATH: {
    text: 'Method does not release lock on all exception paths',
    levels: { 1: WARNING, 2: WARNING },
  },
  OS_OPEN_STREAM: {
    text: 'Method may fail to close stream',
    levels: { 1: WARNING, 2: WARNING },
  },
  OS_OPEN_STREAM_EXCEPTION_PATH: {
    text: 'Method may fail to close stream on exception',
    levels: { 1: WARNING, 2: WARNING },
  },
  ODR_OPEN_DATABASE_RESOURCE: {
    text: 'Method may fail to close database resource',
    levels: { 1: WARNING, 2: WARNING },
  },
  ODR_OPEN_DATABASE_RESOURCE_EXCEPTION_PATH: {
    text: 'Method may fail to close database resource on exception',
    levels: { 1: WARNING, 2: WARNING },
  },
  OBL_UNSATISFIED_OBLIGATION: {
    text: 'Method may fail to clean up stream or resource',
    levels: { 1: WARNING, 2: WARNING },
  },
  OBL_UNSATISFIED_OBLIGATION_EXCEPTION_EDGE: {
    text: 'Method may fail to clean up stream or resource on checked exception',
    levels: { 1: WARNING, 2: WARNING },
  },
};
