const LAYERS = ['base', 'team', 'user'] as const;
export function settings(read: Read) {
  let merged = {};
  for (const layer of LAYERS) merged = { ...merged, ...read(layer) };
  return merged;
}
