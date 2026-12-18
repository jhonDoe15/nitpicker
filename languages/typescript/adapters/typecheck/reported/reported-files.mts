import { existsSync } from 'node:fs';
import { isProjectFile } from '../../static-checks/project-files/project-file.mts';
import type { NativeDiagnostic, ReportsFile } from '../native-api.mts';

const JSON_FILE = /\.json$/u;

export function projectFiles(projectRoot: string): ReportsFile {
  return (fileName) =>
    JSON_FILE.test(fileName) || !existsSync(fileName) || isProjectFile(projectRoot, fileName);
}

export function reportedOf(
  diagnostics: readonly NativeDiagnostic[],
  reportsFile: ReportsFile | undefined,
): readonly NativeDiagnostic[] {
  if (reportsFile === undefined) {
    return diagnostics;
  }
  const known = new Map<string, boolean>();
  function reported(fileName: string): boolean {
    const seen = known.get(fileName);
    if (seen !== undefined) {
      return seen;
    }
    const answer = reportsFile?.(fileName) === true;
    known.set(fileName, answer);
    return answer;
  }
  return diagnostics.filter(({ fileName }) => fileName === undefined || reported(fileName));
}
