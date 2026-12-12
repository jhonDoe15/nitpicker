import { useSyncExternalStore, useCallback } from 'react';
import * as React from 'react';
import { useSyncExternalStore as useShimStore } from 'use-sync-external-store/shim';
import { store } from '../state/store';

const subscribeOnce = (notify) => store.subscribe(notify);
const getSnapshot = () => store.get();

export function Stable() {
  const a = useSyncExternalStore(subscribeOnce, getSnapshot);
  const b = useSyncExternalStore(useCallback((notify) => store.subscribe(notify), []), getSnapshot);
  return <div>{a}{b}</div>;
}

export function Recreated({ id }) {
  const subscribe = (notify) => store.subscribe(id, notify);
  const a = useSyncExternalStore(subscribe, getSnapshot);
  const b = React.useSyncExternalStore((notify) => store.subscribe(notify), getSnapshot);
  const c = useShimStore(function (notify) { return store.subscribe(notify); }, getSnapshot);
  return <div>{a}{b}{c}</div>;
}

export function Fresh() {
  const snapshot = () => ({ items: store.items() });
  const a = useSyncExternalStore(subscribeOnce, snapshot);
  const b = useSyncExternalStore(subscribeOnce, () => store.items().map(String), () => []);
  const c = useSyncExternalStore(subscribeOnce, () => new Map(store.entries()));
  const d = useSyncExternalStore(subscribeOnce, () => new Custom(store));
  return <div>{a}{b}{c}{d}</div>;
}
