import { report, Task, type Handler, type Row } from './types';

enum Level {
  Low = 'low',
  High = 'high',
}

export const reportsKeysInCallback = (names: string[], handlers: Record<string, Handler>) =>
  names.filter((name) => Object.keys(handlers).includes(name));
export function reportsKeysInLoop(names: string[], options: { depth?: number; width?: number }) {
  for (const name of names) {
    if (Object.keys(options).includes(name)) report(name);
  }
}
export const reportsKeysSome = (names: string[], handlers: Record<string, Handler>) =>
  names.filter((name) => Object.keys(handlers).some((key) => key === name));
export const reportsKeysSomeTurned = (names: string[], handlers: Record<string, Handler>) =>
  names.filter((name) => Object.keys(handlers).some((key) => name === key));
export const reportsKeyOfElement = (rows: Row[], handlers: { [id: string]: Handler }) =>
  rows.map((row) => (Object.keys(handlers).includes(row.id) ? 1 : 0));
export const reportsMapKeys = (names: string[], byId: Map<string, Row>) => names.filter((name) => [...byId.keys()].includes(name));
export const reportsMapKeysFrom = (names: string[], byId: ReadonlyMap<string, Row>) => names.filter((name) => Array.from(byId.keys()).includes(name));
export const reportsMapKeysSome = (names: string[], byId: Map<string, Row>) => names.filter((name) => [...byId.keys()].some((key) => key === name));
export const reportsNumberKeysIncludes = (ranks: number[], byRank: Map<number, Row>) => ranks.filter((rank) => [...byRank.keys()].includes(rank));
export const reportsSetValues = (names: string[], allowed: Set<string>) => names.filter((name) => [...allowed].includes(name));
export const reportsSetSome = (names: string[], allowed: ReadonlySet<string>) => names.filter((name) => [...allowed].some((value) => value === name));
export const reportsSetFrom = (names: string[], allowed: Set<string>) => names.filter((name) => !Array.from(allowed).includes(name));
export const reportsEnumObject = (names: string[]) => names.filter((name) => Object.keys(Level).includes(name));
export class Registry {
  private marks: Record<string, Handler> = {};
  reportsKeysOfField(names: string[]) {
    return names.filter((name) => Object.keys(this.marks).includes(name));
  }
}

export const silentOnce = (name: string, handlers: Record<string, Handler>) => Object.keys(handlers).includes(name);
export const silentOnceInHandler = (name: string, allowed: Set<string>) => () => [...allowed].includes(name);
export const silentLiteralRepeat = (handlers: Record<string, Handler>) => ['a', 'b'].filter((name) => Object.keys(handlers).includes(name));
export const silentElementWanted = (names: string[], allowed: Set<string>) => names.map((name) => [...allowed].find((value) => value === name));
export const silentNumberCanBeNaN = (ranks: number[], allowed: Set<number>) => ranks.filter((rank) => [...allowed].some((value) => value === rank));
export const silentKeysOfList = (names: string[], rows: Row[]) => names.filter((name) => Object.keys(rows).includes(name));
export const silentKeysOfClass = (names: string[], task: Task) => names.filter((name) => Object.keys(task).includes(name));
export const silentKeysOfFunction = (names: string[], handler: Handler) => names.filter((name) => Object.keys(handler).includes(name));
export const silentKeysOfError = (names: string[], error: Error) => names.filter((name) => Object.keys(error).includes(name));
export const silentKeysOfAny = (names: string[], value: any) => names.filter((name) => Object.keys(value).includes(name));
export const silentKeysOfObjectType = (names: string[], value: object) => names.filter((name) => Object.keys(value).includes(name));
export function silentHiddenKey(names: string[], options: { depth?: number }) {
  Object.defineProperty(options, 'secret', { value: 1 });
  return names.filter((name) => Object.keys(options).includes(name));
}
export const silentKeyReadsKey = (names: string[], handlers: Record<string, Handler>) =>
  names.filter(() => Object.keys(handlers).some((key) => key === key.trim()));
export const silentOtherQuestion = (names: string[], handlers: Record<string, Handler>) =>
  names.filter((name) => Object.keys(handlers).some((key) => key.startsWith(name)));
export const silentKeyWithEffect = (names: string[], handlers: Record<string, Handler>, next: () => string) =>
  names.filter(() => Object.keys(handlers).includes(next()));
export const silentFormData = (names: string[], form: FormData) => names.filter((name) => [...form.keys()].includes(name));
export const silentValuesOfMap = (rows: Row[], byId: Map<string, Row>) => rows.filter((row) => [...byId.values()].includes(row));
export function silentOwnObject(names: string[], handlers: Record<string, Handler>) {
  const Object = { keys: (value: unknown) => [String(value)] };
  return names.filter((name) => Object.keys(handlers).includes(name));
}
