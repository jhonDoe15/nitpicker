import { existsSync } from 'node:fs';
import path from 'node:path';
import { configError } from '../../../../shared/config.mts';
import { validateJvmSection } from './jvm-section.mts';
import { GRADLE_BUILD_FILES, JAVA_BUILD_TOOLS } from '../java-build.mts';
import { BINARY_NAME } from './spring-roles.mts';
import { fieldOf, fieldsOf, optionalText, textOf } from '../../../../shared/values/readers.mts';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';

const BUILD_TOOL = 'buildTool';
const ANALYZE_GENERATED = 'analyzeGeneratedSources';
const NEVER_RETURNS = 'neverReturns';

export const JAVA_KEYS = [BUILD_TOOL, ANALYZE_GENERATED, NEVER_RETURNS];

const BUILD_FILES: Readonly<Record<string, readonly string[]>> = {
  maven: ['pom.xml'],
  gradle: GRADLE_BUILD_FILES,
};

export function validateJavaBuildSetting(config: unknown): void {
  const java = validateJvmSection(fieldsOf(config), 'java', JAVA_KEYS);
  const buildTool = fieldOf(java, BUILD_TOOL);
  if (buildTool !== undefined && !JAVA_BUILD_TOOLS.some((name) => name === buildTool)) {
    throw configError(`"java.buildTool" must be one of: ${JAVA_BUILD_TOOLS.join(', ')}`);
  }
  const analyzeGenerated = fieldOf(java, ANALYZE_GENERATED);
  if (analyzeGenerated !== undefined && typeof analyzeGenerated !== 'boolean') {
    throw configError('"java.analyzeGeneratedSources" must be true or false');
  }
  const neverReturns = fieldOf(java, NEVER_RETURNS);
  if (neverReturns !== undefined && !isBinaryNameList(neverReturns)) {
    throw configError(
      '"java.neverReturns" must be an array of "<class>.<method>" names, ' +
        'such as "com.example.web.Responses.fail"',
    );
  }
}

function isBinaryNameList(value: unknown): boolean {
  return Array.isArray(value) && value.every((name) => BINARY_NAME.test(textOf(name)));
}

export function rejectMissingConfiguredBuild(config: unknown, projectRoot: string): void {
  const tool = optionalText(fieldOf(fieldOf(config, 'java'), BUILD_TOOL));
  const files = BUILD_FILES[tool ?? ''] ?? [];
  if (
    tool === undefined ||
    files.some((name) => existsSync(insideFolder(projectRoot, name, 'Build file')))
  ) {
    return;
  }
  const other = JAVA_BUILD_TOOLS.find((name) => name !== tool);
  throw configError(
    `"java.buildTool" is "${tool}", but ${projectRoot} has no ${files.join(' or ')}. ` +
      `Run nitpicker from the project's folder, or set "java.buildTool" to "${String(other)}" or remove it.`,
  );
}
