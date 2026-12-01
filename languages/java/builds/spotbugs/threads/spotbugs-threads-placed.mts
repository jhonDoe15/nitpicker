import type { Placed } from '../spotbugs-placed-type.mts';

const ERROR = 'error';
const WARNING = 'warning';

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
  NN_NAKED_NOTIFY: { text: 'Naked notify', levels: { 2: WARNING } },
};
