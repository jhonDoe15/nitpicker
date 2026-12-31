import type { Placed } from '../typed/placement.mts';

const ERROR = 'error';
const NOTE = 'note';
const WARNING = 'warning';

export const STATIC_PATTERNS: readonly string[] = [
  'LI_LAZY_INIT_STATIC',
  'LI_LAZY_INIT_UPDATE_STATIC',
  'SSD_DO_NOT_USE_INSTANCE_LOCK_ON_SHARED_STATIC_DATA',
  'ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD',
];

export const STATIC_PLACED: Readonly<Record<string, Placed>> = {
  LI_LAZY_INIT_STATIC: {
    text: 'Incorrect lazy initialization of static field',
    levels: { 2: WARNING },
  },
  LI_LAZY_INIT_UPDATE_STATIC: {
    text: 'Incorrect lazy initialization and update of static field',
    levels: { 1: ERROR, 2: ERROR },
  },
  SSD_DO_NOT_USE_INSTANCE_LOCK_ON_SHARED_STATIC_DATA: {
    text: 'Instance level lock was used on a shared static data',
    levels: { 2: WARNING },
  },
  ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD: {
    text: 'Write to static field from instance method',
    levels: { 1: NOTE, 2: NOTE },
  },
};

export const STATIC_DETECTORS: Readonly<Record<string, readonly string[]>> = {
  LazyInit: ['LI_LAZY_INIT_STATIC', 'LI_LAZY_INIT_UPDATE_STATIC'],
  FindInstanceLockOnSharedStaticData: ['SSD_DO_NOT_USE_INSTANCE_LOCK_ON_SHARED_STATIC_DATA'],
};
