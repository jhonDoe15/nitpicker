export const ENGINE_FINDINGS_FILE = 'NITPICKER_ENGINE_LINT_FINDINGS';

const source: { file: string | undefined } = { file: undefined };

export function replayEngineFindingsFrom(file: string | undefined): void {
  source.file = file;
}

export function engineFindingsFile(): string | undefined {
  return source.file;
}

/** The environment that hands a process the findings the engine gave, when there are any. */
export function findingsEnvironment(replay: string | undefined): Readonly<Record<string, string>> {
  return replay === undefined ? {} : { [ENGINE_FINDINGS_FILE]: replay };
}
