import { withEngineSetting } from '../../../../../shared/engine/setting/engine-setting.mts';
import { statedValueFindings } from '../../../../../shared/engine-checks/stated-values/stated-values.mts';
import { listOf } from '../../../../../shared/values/readers.mts';
import { findingsOf, type JavaFinding, type JavaPolicy } from '../../typed/java-values.mts';

export function jvmStatedValueFindings(
  projectRoot: string,
  modules: readonly { readonly file: string }[],
  { exceptions, engineSetting }: Pick<JavaPolicy, 'exceptions' | 'engineSetting'>,
): JavaFinding[] {
  return findingsOf(
    statedValueFindings({
      projectRoot,
      files: modules.map(({ file }) => file),
      environment: withEngineSetting(process.env, engineSetting),
      analyzerName: 'structure',
      exceptions: listOf(exceptions),
    }),
  );
}
