export function settings(base: Settings, team: Settings) {
  let merged = {};
  for (const layer of [base, team]) merged = { ...merged, ...layer };
  return merged;
}
