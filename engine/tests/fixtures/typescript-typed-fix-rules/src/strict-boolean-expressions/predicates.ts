export function predicates(rows: (number | undefined)[], names: (string | null)[]) {
  rows.filter((row) => row);
  rows.filter(row => row);
  rows.some((row, index) => index);
  rows.find(function (row) {
    return row;
  });
  rows.every(function named(row: number | undefined, /* ) */) {
    return row;
  });
  names.filter(() => names.length);
  names.filter(<T,>(name: T) => name);
  return names.findIndex((name): string | null => name);
}
