import { statedValueFindings } from '../../../../../shared/engine-checks/stated-values/stated-values.mts';
import { findingsOf, type JavaFinding } from '../../typed/java-values.mts';

export function jvmStatedValueFindings(
  projectRoot: string,
  modules: readonly { readonly file: string }[],
  exceptions: readonly unknown[],
): JavaFinding[] {
  return findingsOf(
    statedValueFindings({
      projectRoot,
      files: modules.map(({ file }) => file),
      environment: process.env,
      analyzerName: 'structure',
      exceptions,
    }),
  );
}
