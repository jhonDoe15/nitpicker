export const sort = (names: string[]) => names.toSorted((a, b) => a.localeCompare(b, 'de'));
