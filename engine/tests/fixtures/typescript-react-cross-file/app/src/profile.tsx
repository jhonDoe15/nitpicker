import { use } from 'react';
import loadAll, { loadUser, loadTeam, loadRole, readUser, loadCached } from './api';

export function Imported({ id }: { id: string }) {
  const user = use(loadUser(id));
  const team = use(loadTeam(id));
  const role = use(loadRole(id));
  const all = use(loadAll());
  return <p>{user.name}{team.name}{role.name}{all.length}</p>;
}

export function Cached({ id }: { id: string }) {
  const user = use(readUser(id));
  const team = use(loadCached(id));
  return <p>{user.name}{team.name}</p>;
}

export function Local({ id }: { id: string }) {
  async function load() { return id; }
  const arrow = async () => id;
  const a = use(load());
  const b = use(arrow());
  const c = use((async () => id)());
  const d = use(new Promise((resolve) => resolve(id)) as Promise<string>);
  return <p>{a}{b}{c}{d}</p>;
}

export function Chained({ id }: { id: string }) {
  const pending = fetch(id).then((response) => response.json());
  const first = use(pending);
  const all = use(Promise.all([fetch(id), fetch(id)]));
  const settled = use(Promise.allSettled([]));
  const last = use(fetch(id).finally(() => undefined));
  return <p>{first}{all}{settled}{last}</p>;
}

export function Passed({ promise }: { promise: Promise<string> }) {
  const value = use(promise);
  const same = use(promise.then((text) => text));
  return <p>{value}{same}</p>;
}

export async function Server({ id }: { id: string }) {
  const user = use(loadUser(id));
  return <p>{user.name}</p>;
}

export function Shadowed({ id }: { id: string }) {
  const Promise = { all: (items: unknown[]) => items };
  const value = use(Promise.all([id]));
  return <p>{String(value)}</p>;
}

export function Namespaced({ id }: { id: string }) {
  const value = React.use(loadUser(id));
  return <p>{value.name}</p>;
}
