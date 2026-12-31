export const IO_CALL_IN_LOOP = 'IoCallInLoop';
export const ACCUMULATOR_COPY_IN_LOOP = 'AccumulatorCopyInLoop';
export const LAZY_RELATION_IN_LOOP = 'LazyRelationInLoop';
export const REMOTE_CALL_IN_TRANSACTION = 'RemoteCallInTransaction';
export const REMOTE_CALL_UNDER_LOCK = 'RemoteCallUnderLock';
export const RETRY_WITHOUT_IDEMPOTENCY = 'RetryWithoutIdempotency';
export const DUAL_WRITE_WITHOUT_OUTBOX = 'DualWriteWithoutOutbox';
export const GRAPHQL_FIELD_PER_PARENT = 'GraphqlFieldPerParent';
export const REACTIVE_LOOKUP_PER_ELEMENT = 'ReactiveLookupPerElement';
export const ROWS_CHANGED_IN_MEMORY = 'RowsChangedInMemory';
export const ENTITY_LOADED_FOR_ONE_COLUMN = 'EntityLoadedForOneColumn';
export const ENTITY_LOADED_FOR_EXISTENCE = 'EntityLoadedForExistence';
export const RETRY_WITH_STALE_OBJECT = 'RetryWithStaleObject';
export const CHECK_THEN_WRITE_WITHOUT_LOCK = 'CheckThenWriteWithoutLock';
export const ASYNC_METHOD_DOES_BLOCKING_WORK = 'AsyncMethodDoesBlockingWork';
export const WAIT_ON_ASYNC_TWIN = 'WaitOnAsyncTwin';
export const JOB_LOOP_WITHOUT_ITEM_ISOLATION = 'JobLoopWithoutItemIsolation';
export const SOFT_DELETE_FILTER_MISSING = 'SoftDeleteFilterMissing';
export const DELETED_ITEM_IN_MEMORY = 'DeletedItemInMemory';
export const HANDLER_WITHOUT_AUTH = 'HandlerWithoutAuth';
export const OVERRIDE_DROPS_BASE_STATE = 'OverrideDropsBaseState';
export const STATIC_IO_ACCESS = 'StaticIoAccess';
export const ENTITY_RELOADED_AFTER_BULK_UPDATE = 'EntityReloadedAfterBulkUpdate';
export const ASYNC_READ_BEFORE_COMMIT = 'AsyncReadBeforeCommit';
export const SWALLOWED_ROLLBACK = 'SwallowedRollback';
export const LOST_UPDATE = 'LostUpdate';
export const LAST_DAY_LEFT_OUT = 'LastDayLeftOut';
export const NOT_FOUND_NEVER_THROWN = 'NotFoundNeverThrown';

export const EFFECTS_RULE_NAMES: readonly string[] = [
  IO_CALL_IN_LOOP,
  ACCUMULATOR_COPY_IN_LOOP,
  LAZY_RELATION_IN_LOOP,
  REMOTE_CALL_IN_TRANSACTION,
  REMOTE_CALL_UNDER_LOCK,
  RETRY_WITHOUT_IDEMPOTENCY,
  DUAL_WRITE_WITHOUT_OUTBOX,
  GRAPHQL_FIELD_PER_PARENT,
  REACTIVE_LOOKUP_PER_ELEMENT,
  ROWS_CHANGED_IN_MEMORY,
  ENTITY_LOADED_FOR_ONE_COLUMN,
  ENTITY_LOADED_FOR_EXISTENCE,
  RETRY_WITH_STALE_OBJECT,
  CHECK_THEN_WRITE_WITHOUT_LOCK,
  ASYNC_METHOD_DOES_BLOCKING_WORK,
  WAIT_ON_ASYNC_TWIN,
  JOB_LOOP_WITHOUT_ITEM_ISOLATION,
  SOFT_DELETE_FILTER_MISSING,
  DELETED_ITEM_IN_MEMORY,
  HANDLER_WITHOUT_AUTH,
  OVERRIDE_DROPS_BASE_STATE,
  STATIC_IO_ACCESS,
  ENTITY_RELOADED_AFTER_BULK_UPDATE,
  ASYNC_READ_BEFORE_COMMIT,
  SWALLOWED_ROLLBACK,
  LOST_UPDATE,
  LAST_DAY_LEFT_OUT,
  NOT_FOUND_NEVER_THROWN,
];
