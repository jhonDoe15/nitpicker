import { readFileSync } from 'node:fs';
import { filesUnder } from '../../../../shared/filesystem.mts';

export function textsUnder(
  directory: string,
  { skipped, accepts }: { readonly skipped: ReadonlySet<string>; readonly accepts: RegExp },
): string[] {
  const files = filesUnder(directory, {
    skipDirectory: (_absolute, entry) => entry.name.startsWith('.') || skipped.has(entry.name),
  });
  return [...files].filter((file) => accepts.test(file)).map((file) => readFileSync(file, 'utf8'));
}
