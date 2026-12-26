export const PRESET_OF_COMMAND: ReadonlyMap<string, string> = new Map([
  ['go-analyzer', 'go'],
  ['rust-analysis', 'rust'],
]);

export const CHECK_COMMAND_NAMES: ReadonlySet<string> = new Set([
  'hygiene',
  'history',
  ...PRESET_OF_COMMAND.keys(),
]);
