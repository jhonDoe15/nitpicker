import path from 'node:path';
import { writtenFile } from '../../../../../shared/engine/engine-run.mts';

export function visibleArguments(
  reportDir: string,
  auxiliary: readonly string[] | undefined,
): string[] {
  return auxiliary === undefined
    ? []
    : [
        '--spotbugs-classpath',
        writtenFile(path.join(reportDir, 'spotbugs-engine-visible.txt'), auxiliary.join('\n')),
      ];
}
