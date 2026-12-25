import path from 'node:path';

const DEFAULT_OUTPUTS = { diff: 'reports/quality/diff', snapshot: 'reports/quality/snapshot' };
const PLAIN = /^[\w./:@%+=,-]+$/u;

function shellQuoted(text: string): string {
  return PLAIN.test(text) ? text : `'${text.replaceAll("'", String.raw`'\''`)}'`;
}

function isInside(folder: string, root: string): boolean {
  return folder === root || folder.startsWith(`${root}${path.sep}`);
}

type ShownRun = { readonly snapshot: boolean; readonly projectRoot?: string | undefined };

export function showCommandOf(
  diagnosticsPath: string,
  { snapshot, projectRoot = process.cwd() }: ShownRun,
): string {
  const folder = path.dirname(diagnosticsPath);
  const usual = path.resolve(projectRoot, DEFAULT_OUTPUTS[snapshot ? 'snapshot' : 'diff']);
  const isFound = path.resolve(folder) === usual && isInside(process.cwd(), projectRoot);
  const output = isFound ? '' : ` --output ${shellQuoted(folder.replaceAll('\\', '/'))}`;
  return `npx nitpicker show${snapshot ? ' --all' : ''}${output}`;
}
