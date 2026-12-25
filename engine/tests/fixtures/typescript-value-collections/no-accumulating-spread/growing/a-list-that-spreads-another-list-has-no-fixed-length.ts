export function settings(base: Settings, layers: Settings[]) {
  let merged = {};
  for (const layer of [base, ...layers]) merged = { ...merged, ...layer };
  return merged;
}
