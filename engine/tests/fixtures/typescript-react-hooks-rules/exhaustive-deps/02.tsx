import { useCallback, useEffect, useEffectEvent, useImperativeHandle, useMemo, useReducer } from 'react';

let outside = 0;

export function Panel(props: { id: string; onSave: () => void; items: string[] }, ref: unknown) {
  const [state, dispatch] = useReducer(reduce, { count: 0 });
  const onTick = useEffectEvent(() => props.onSave());
  const settings = props.items.length > 0 ? { dense: true } : null;
  function handle() {
    return state.count;
  }
  let last = 0;
  useEffect(() => {
    last = state.count;
    onTick();
  }, [onTick, state.count]);
  useEffect(() => {
    console.log(props.id, settings);
  }, [...props.items, 'id', 42, props.id.length > 0, outside]);
  useMemo(() => handle(), [handle]);
  useCallback(handle, []);
  useCallback(props.onSave, []);
  useMemo(() => props.items);
  useImperativeHandle(ref, () => ({ state }), [dispatch]);
  useEffect(() => {
    props.onSave();
  }, [props.items, outside]);
  return useEffect(missing, [state] as const);
}

function reduce(state: { count: number }) {
  return state;
}
declare const missing: () => void;
