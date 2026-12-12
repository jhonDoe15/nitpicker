import type { Placed } from '../typed/placement.mts';

const ERROR = 'error';
const WARNING = 'warning';
const NOTE = 'note';

export const THREADS_PLACED: Readonly<Record<string, Placed>> = {
  JLM_JSR166_LOCK_MONITORENTER: {
    text: 'Synchronization performed on Lock',
    levels: { 1: ERROR },
    fieldsUnderMethod: true,
  },
  JLM_JSR166_UTILCONCURRENT_MONITORENTER: {
    text: 'Synchronization performed on util.concurrent instance',
    levels: { 2: ERROR },
    fieldsUnderMethod: true,
  },
  VO_VOLATILE_INCREMENT: {
    text: "An increment to a volatile field isn't atomic",
    levels: { 2: WARNING },
  },
  VO_VOLATILE_REFERENCE_TO_ARRAY: {
    text: "A volatile reference to an array doesn't treat the array elements as volatile",
    levels: { 2: WARNING },
  },
  JML_JSR166_CALLING_WAIT_RATHER_THAN_AWAIT: {
    text: 'Using monitor style wait methods on util.concurrent abstraction',
    levels: { 1: WARNING, 2: WARNING },
  },
  AT_STALE_THREAD_WRITE_OF_PRIMITIVE: {
    text: 'This write of this shared primitive variable may not be visible to other threads',
    levels: { 2: WARNING },
  },
  AT_NONATOMIC_64BIT_PRIMITIVE: {
    text: 'This write of this 64-bit primitive variable may not be atomic',
    levels: { 2: WARNING },
  },
  AT_NONATOMIC_OPERATIONS_ON_SHARED_VARIABLE: {
    text: 'Operation on shared variable is not atomic',
    levels: { 2: WARNING },
  },
  AT_OPERATION_SEQUENCE_ON_CONCURRENT_ABSTRACTION: {
    text: 'Sequence of calls to concurrent abstraction may not be atomic',
    levels: { 2: WARNING },
    placement: 'relative',
  },
  UG_SYNC_SET_UNSYNC_GET: {
    text: 'Unsynchronized get method, synchronized set method',
    levels: { 2: WARNING },
  },
  SWL_SLEEP_WITH_LOCK_HELD: {
    text: 'Method calls Thread.sleep() with a lock held',
    levels: { 2: WARNING },
  },
  TLW_TWO_LOCK_WAIT: {
    text: 'Wait with two locks held',
    levels: { 1: WARNING },
  },
  MWN_MISMATCHED_WAIT: {
    text: 'Mismatched wait()',
    levels: { 3: NOTE },
  },
  MWN_MISMATCHED_NOTIFY: {
    text: 'Mismatched notify()',
    levels: { 3: NOTE },
  },
  NP_SYNC_AND_NULL_CHECK_FIELD: {
    text: 'Synchronize and null check on the same field.',
    levels: { 2: WARNING },
  },
  IS2_INCONSISTENT_SYNC: { text: 'Inconsistent synchronization', levels: { 2: NOTE } },
  NN_NAKED_NOTIFY: { text: 'Naked notify', levels: { 2: WARNING } },
};
