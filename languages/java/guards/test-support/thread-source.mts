import { blanked } from '../../ingest/source-text.mts';
import type { ForbiddenUse } from '../forbidden/forbidden-types.mts';
import { threadNote } from '../forbidden/thread-rank.mts';

export const THREAD_FILE = 'src/main/java/demo/Work.java';
export const STARTUP_NOTE = 'Started once at startup, so this is a note, not a failure.';
export const PACING_NOTE =
  'It paces a polling, worker or bounded retry loop, so this is a note, not a failure.';

/**
 * The thread-rank note for the use on the line marked `// here` in a class body made of `lines`,
 * declared by `header` (annotations included), so each test reads as the Java it ranks.
 */
export function noteOf(
  rule: string,
  lines: readonly string[],
  file = THREAD_FILE,
  header = 'class Work {',
): string | undefined {
  const source = ['package demo;', '', header, ...lines, '}'];
  const line = source.findIndex((text) => text.includes('// here')) + 1;
  const use: ForbiddenUse = {
    signature: 's',
    rule,
    text: 't',
    className: 'demo.Work',
    fileName: 'Work.java',
    file,
    line,
  };
  return threadNote(use, (wanted) => (wanted === file ? blanked(source.join('\n')) : undefined));
}
