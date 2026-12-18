import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';

export async function withMovesFile<T>(
  moves: ReadonlyMap<string, string>,
  operation: (file: string | undefined) => Promise<T>,
): Promise<T> {
  if (moves.size === 0) {
    return await operation(undefined);
  }
  const directory = await mkdtemp(path.join(tmpdir(), 'nitpicker-moves-'));
  const movesFile = path.join(directory, 'moves.json');
  try {
    await writeFile(movesFile, JSON.stringify([...moves]));
    return await operation(movesFile);
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}
