import { existsSync, readFileSync } from 'node:fs';

export function cachedSources<Source>(
  locate: (file: string) => string | undefined,
  read: (text: string) => Source,
): (file: string) => Source | undefined {
  const sources = new Map<string, Source | undefined>();
  return (file) => {
    if (!sources.has(file)) {
      const absolute = locate(file);
      const exists = absolute !== undefined && existsSync(absolute);
      sources.set(file, exists ? read(readFileSync(absolute, 'utf8')) : undefined);
    }
    return sources.get(file);
  };
}
