export const SESSIONS_VARIABLE = 'NITPICKER_ENGINE_SESSIONS';
export const SESSION_STATS_VARIABLE = 'NITPICKER_ENGINE_SESSION_STATS';

export function exportSessionsRoot(root: string): () => void {
  const previous = process.env[SESSIONS_VARIABLE];
  process.env[SESSIONS_VARIABLE] = root;
  return () => {
    if (previous === undefined) {
      Reflect.deleteProperty(process.env, SESSIONS_VARIABLE);
    } else {
      process.env[SESSIONS_VARIABLE] = previous;
    }
  };
}
