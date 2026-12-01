import type { Placed } from '../spotbugs-placed-type.mts';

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

export const RESOURCE_PATTERNS: readonly string[] = [
  ...UNRELEASED_LOCK_PATTERNS,
  ...OPEN_STREAM_PATTERNS,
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
};
