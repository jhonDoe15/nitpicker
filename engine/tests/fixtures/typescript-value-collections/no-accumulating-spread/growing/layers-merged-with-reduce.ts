export const settings = (base: Settings, team: Settings) =>
  [base, team].reduce((all, layer) => ({ ...all, ...layer }), {});
