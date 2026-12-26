import { readFileSync } from 'node:fs';
import { containedPath } from '../../../../core/fix/tool-steps/paths/contained-path.mts';
import { isExcepted } from '../../../../shared/hygiene/rules.mts';
import { PACKAGE_RULE_IDS } from '../../../../shared/project-rules/hygiene-rules.mts';
import { fieldOf, fieldsOf, listOf, parseJson } from '../../../../shared/values/readers.mts';

const SECTIONS = ['dependencies', 'devDependencies', 'optionalDependencies', 'peerDependencies'];

export function exceptedDependencies(
  projectRoot: string,
  manifests: readonly string[],
  headPolicy: unknown,
): string[] {
  const exceptions = listOf(fieldOf(headPolicy, 'exceptions'));
  return manifests.flatMap((file) => {
    const manifest = parseJson(readFileSync(containedPath(projectRoot, file), 'utf8'));
    return SECTIONS.flatMap((section) => Object.keys(fieldsOf(fieldOf(manifest, section)))).filter(
      (name) =>
        isExcepted(exceptions, {
          rule: PACKAGE_RULE_IDS.unusedDependency,
          path: file,
          packageName: name,
          symbol: name,
        }),
    );
  });
}
