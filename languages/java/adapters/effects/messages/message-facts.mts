type Method = { readonly method: string };
type CallPath = { readonly path: readonly string[] };
type Held = { readonly scope: string; readonly holder: string };

export type LoopIoFact = Method &
  CallPath & {
    readonly kind: string;
    readonly form?: string | undefined;
    readonly store?: string | undefined;
  };
export type AccumulatorFact = Method & { readonly variable: string; readonly form: string };
export type LazyRelationFact = Method & {
  readonly entity: string;
  readonly relation: string;
  readonly origin: string;
};
export type HeldCallFact = Method & CallPath & Held;
export type RetryWriteFact = HeldCallFact & {
  readonly write: 'payment' | 'insert' | 'message';
};
export type DualWriteFact = Method &
  CallPath & { readonly form: string; readonly write: readonly string[] };
export type GraphqlFact = Method &
  CallPath & { readonly framework: 'spring' | 'dgs'; readonly kind: string };
export type ReactiveFact = Method & CallPath & { readonly kind: string; readonly limited: boolean };
export type RowsChangedFact = Method & {
  readonly form: string;
  readonly origin: string;
  readonly entity: string;
};
export type OneColumnFact = Method & {
  readonly entity: string;
  readonly property: string;
  readonly origin: string;
};
export type ExistenceFact = Method & { readonly form: string; readonly origin: string };
export type StaleRetryFact = Method & {
  readonly scope: string;
  readonly object: string;
  readonly write: string;
};
export type AsyncBlockingFact = Method & CallPath & { readonly wrapper: string };
export type AsyncTwinFact = Method & { readonly async: string; readonly sync: string };
export type SoftDeleteFact = {
  readonly entity: string;
  readonly column: string;
  readonly read: string;
  readonly filtered: number;
  readonly total: number;
};
export type InMemoryFact = {
  readonly entity: string;
  readonly flag: string;
  readonly source: string;
  readonly guarded: number;
  readonly units: number;
};
export type HandlerAuthFact = {
  readonly shape: string;
  readonly declared: number;
  readonly total: number;
};
export type JobLoopFact = Method &
  CallPath & { readonly job: string; readonly kind: 'database' | 'remote' };
export type UncommittedRowFact = Method &
  CallPath & { readonly scope: string; readonly entity: string; readonly write: string };
export type SwallowedRollbackFact = Method &
  CallPath & { readonly scope: string; readonly transaction: string; readonly caught: string };
export type LostUpdateFact = Method & {
  readonly value: string;
  readonly library: 'jpa' | 'jdbc' | 'mybatis' | 'mongodb';
} & (
    | {
        readonly reason:
          'none' | 'lateLock' | 'lockWithoutTransaction' | 'limitOnly' | 'readAgainOnSave';
      }
    | { readonly reason: 'queryIgnoresVersion' | 'columnIgnoresVersion' }
    | { readonly reason: 'defaultLevel'; readonly database: string }
    | { readonly reason: 'level'; readonly level: string; readonly database: string }
    | { readonly reason: 'ownCall'; readonly level: string }
    | { readonly reason: 'joined'; readonly level: string; readonly outer: string }
  );
export type NotFoundFact = Method & { readonly repository: string };
export type LeftOutDayFact = Method & {
  readonly value: string;
  readonly reason: 'picked' | 'lastDay' | 'sameDay';
};
export type CheckThenWriteFact = Method & { readonly read: string; readonly write: string };
export type ReloadedFact = Method & {
  readonly form: 'shared' | 'callback' | 'apart';
  readonly entity: string;
  readonly property: string;
  readonly query: string;
  readonly first: string;
  readonly again: string;
};
export type StaticAccessFact = Method &
  CallPath & { readonly holder: string; readonly kind: string };
export type BaseStateFact = Method & { readonly field: string; readonly reader: string };
