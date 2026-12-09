import { useSelector, shallowEqual, useStore as useReduxStore } from 'react-redux';
import { create, useStore } from 'zustand';
import { useCalendarStore, usePlainStore, useAppSelector, useUntyped, useRenamedStore } from '../state/stores';
import { useCalendar, useDefaultStore } from '../state';
import { usePlainStore as usePlainFromAlias } from '@state/index';
import { useOther } from 'store-kit';

const useLocalStore = create((set) => ({ items: [] }));

export function Panel({ store }) {
  const a = useSelector((state) => ({ user: state.user }));
  const b = useSelector((state) => state.items.filter(Boolean), shallowEqual);
  const c = useCalendarStore((s) => [s.startHour, s.endHour]);
  const d = usePlainStore((s) => Object.keys(s));
  const e = useAppSelector((state) => state.todos.map((todo) => todo.id));
  const f = useCalendar((s) => ({ start: s.startHour }));
  const g = useDefaultStore((s) => Object.entries(s));
  const h = useLocalStore((s) => s.items.toSorted());
  const i = useStore(store, (s) => ({ items: s.items }));
  const j = useRenamedStore((s) => ({ items: s.items }));
  const k = usePlainFromAlias((s) => Object.fromEntries(s.items));
  const calm = [
    useSelector((state) => state.user),
    useCalendarStore((s) => s.startHour),
    useUntyped((state) => ({ user: state.user })),
    useOther((s) => ({ items: s.items })),
    useReduxStore((s) => ({})),
    useStore((s) => ({ items: s.items })),
  ];
  return <div>{calm.length}</div>;
}
