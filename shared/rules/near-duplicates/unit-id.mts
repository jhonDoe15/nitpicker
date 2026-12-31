function unitIdOf({ file, name }: { readonly file: string; readonly name: string }): string {
  return `${file}#${name}`;
}

export function identifiedUnits<Unit extends { readonly file: string; readonly name: string }>(
  units: readonly Unit[],
): ReadonlyMap<string, Unit> {
  const seen = new Map<string, number>();
  return new Map(
    units.map((unit) => {
      const id = unitIdOf(unit);
      const count = (seen.get(id) ?? 0) + 1;
      seen.set(id, count);
      return [count === 1 ? id : `${id}\u0001${String(count)}`, unit];
    }),
  );
}
