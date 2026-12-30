import path from 'node:path';

const HOST_ENTRY = 'analyzer-host';

/** Whether this process runs one analyzer after another, so that what a tool loads serves the next one too. */
export function isAnalyzerHost(entry: string | undefined = process.argv[1]): boolean {
  return entry !== undefined && path.parse(entry).name === HOST_ENTRY;
}
