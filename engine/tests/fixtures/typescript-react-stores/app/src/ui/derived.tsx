import { memo, useMemo } from 'react';
import { connect, useSelector, shallowEqual } from 'react-redux';
import { connect as other } from './queue';
import { create } from 'zustand';

const Row = memo(function Row(props) { return <li />; });
const NONE = [];

export function Page({ user, tags, limit, pick }) {
  const shown = tags.filter((tag) => tag.open);
  const kept = useMemo(() => tags.filter((tag) => tag.open), [tags]);
  const either = limit > 0 ? shown : [];
  const loop = limit ?? loop;
  return (
    <>
      <Row tags={shown} names={tags.map((tag) => tag.name)} />
      <Row tags={[...tags].sort(byRank)} keys={Object.keys(user)} map={Object.fromEntries(tags)} />
      <Row tags={tags ?? []} other={either} loop={loop} />
      <Row tags={limit ? tags.toSorted() : []} />
      <Row onPick={limit ? () => pick(1) : undefined} icon={limit || <span />} />
      <Row tags={kept} text={tags.map(String).join()} name={user.name.slice(0, 2)} none={tags ?? NONE} />
      <Row name={user.name ?? 0} flag={limit && tags.filter(Boolean)} />
    </>
  );
}

export function Loaded({ id, byId }) {
  const { data } = useQuery();
  const found = api.useTags();
  return (
    <>
      <Row tags={data?.items ?? []} />
      <Row tags={data ? data.items : []} />
      <Row tags={found[id] ?? []} />
      <Row tags={byId?.tags || []} />
      <Row tags={data?.items.filter(Boolean) ?? []} />
    </>
  );
}

const SLICE = 'features/base';
const useShop = create((set) => ({ filters: undefined }));
const selectOpen = (state) => state.users.filter(isOpen);
function selectNames(state) { return state.users.map((user) => user.name); }
const selectUsers = (state) => state.users;
export const useAll = (id) => [
  useSelector((state) => state.orders[id] ?? []),
  useSelector((state) => (state.ready ? state.list : [])),
  useSelector((state) => state.orders[id] ?? NONE),
  useSelector(selectOpen),
  useSelector((state) => selectList(state) ?? []),
  useSelector((state) => state.byId.get(id) ?? []),
  useSelector((state) => state.todos ?? []),
  useSelector((state) => state['todos'] ?? []),
  useSelector((state) => state.byId[id]?.tags ?? []),
  useSelector((state) => getApp(state)?.rights ?? []),
  useSelector((state) => getAll(state)[id] ?? []),
  useSelector((state) => state.items.get('fixed') ?? []),
  useSelector((state) => state[SLICE] || {}),
  useSelector((state) => {
    const entry = state.byId[id];
    return entry?.tags ?? [];
  }),
  useSelector((state) => {
    if (!state.on) return [];
    return state.list;
  }),
  useSelector(selectNames),
  useSelector(selectUsers),
  useSelector(selectOpen, shallowEqual),
  useShop((state) => state.filters || {}),
  useShop(selectOpen),
  useSelector((state) => [...state.items].reverse()),
];

const mapState = (state, own) => ({ users: state.users.filter(isOpen), open: state.open, 'all': state.a || {} });
function namesOf(state, own) {
  const names = own.shared ? (state.names[own.id] ?? []) : [];
  const props = { names, count: names.length };
  return props;
}
function makeMapState() {
  const selectAll = (state) => state.a;
  return (state, own) => ({ names: (state.remotes[own.id] ?? NONE).map((remote) => remote.name), all: selectAll(state) });
}
export const A = connect(mapState)(Row);
export const B = connect(mapState, null)(Row);
export const C = connect(namesOf, undefined, undefined, { pure: true })(Row);
export const D = connect(makeMapState)(Row);
export const E = connect(() => (state) => ({ list: state.x.map(Number) }))(Row);
export const F = connect(mapState, null, merge)(Row);
export const G = connect(mapState, null, null, { areStatePropsEqual: same })(Row);
export const H = connect(mapState, null, null, options)(Row);
export const I = other(mapState)(Row);
function guarded(state) {
  if (!state.channel) return { members: [], channel: {}, all: state.all.filter(Boolean) };
  return { members: state.members };
}
export const J = connect(guarded)(Row);
export const K = connect(mapState, null, null, { pure: false })(Row);
