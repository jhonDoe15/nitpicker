const JVM_FILE = /\.(?:java|kts?)$/u;

export function unitIdOf({ file, name }: { readonly file: string; readonly name: string }): string {
  return `${file}#${name}`;
}

/** The units by identity. A repeated identity gets its count, as the engine gives it (`unique_ids`). */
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

export function isJvmFile({ file }: { readonly file: string }): boolean {
  return JVM_FILE.test(file);
}
