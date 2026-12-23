const WARNED_KEY = Symbol.for('nitpicker.replaced-tool-notices');

function isLineSet(value: unknown): value is Set<string> {
  return value instanceof Set;
}

function warnedLines(): Set<string> {
  const known: unknown = Reflect.get(globalThis, WARNED_KEY);
  if (isLineSet(known)) {
    return known;
  }
  const created = new Set<string>();
  Reflect.set(globalThis, WARNED_KEY, created);
  return created;
}

function replacedToolMessage(tool: string, reason: string, instead: string): string {
  return `${tool} cannot start (${reason}); using ${instead} instead.`;
}

function warnOnce(message: string): void {
  const warned = warnedLines();
  if (!warned.has(message)) {
    warned.add(message);
    process.emitWarning(message);
  }
}

export function noteReplacedTool(tool: string, reason: string, instead: string): void {
  warnOnce(replacedToolMessage(tool, reason, instead));
}

export function replacedToolNotices(tool: string): readonly string[] {
  return [...warnedLines()].filter((line) => line.startsWith(`${tool} (`));
}

export function noteFailedDownload(build: string, reason: string): void {
  warnOnce(`could not download ${build} (${reason}).`);
}
