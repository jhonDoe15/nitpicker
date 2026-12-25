interface Row {
  id: string;
  open: boolean;
}

export const silentLastWithoutFindLast = (rows: Row[]) => rows.filter((row) => row.open).pop();
export const silentReverseWithoutFindLast = (rows: Row[]) => [...rows].reverse().find((row) => row.open);
export const silentKeysWithoutHasOwn = (names: string[], byName: Record<string, Row>) => names.filter((name) => Object.keys(byName).includes(name));
export const reportsSome = (rows: Row[], id: string) => rows.filter((row) => row.open).some((row) => row.id === id);
export const reportsHas = (names: string[], allowed: Set<string>) => names.filter((name) => [...allowed].includes(name));
