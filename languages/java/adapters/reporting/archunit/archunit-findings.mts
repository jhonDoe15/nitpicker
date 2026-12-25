import { existsSync, readdirSync, readFileSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { ingestArchunit } from '../../../ingest/archunit.mts';
import { publicUserFinder } from './public-users.mts';
import { exceptionMatcher } from '../../../../../shared/rules/exceptions.mts';
import { inModule } from '../../../builds/paths/module-path.mts';
import { isGeneratedSourcePath } from '../../generated/generated-sources.mts';
import { readSpringArchFindings } from '../../spring-arch/spring-arch.mts';
import { featureFaceMatcher } from '../../spring-arch/contract-types.mts';
import { sourceFileOf, sourceLocator } from '../../source-locator/source-locator.mts';
import { insideFolder } from '../../../../../shared/paths/contained-path.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import type { ModuleContext } from '../typed/module-context.mts';

type ResolvePath = (className: string, fileName: string | undefined) => string | undefined;

function pathResolver({
  projectRoot,
  sourceRoots,
  manifest,
}: Pick<ModuleContext, 'projectRoot' | 'sourceRoots' | 'manifest'>): ResolvePath {
  const locate = sourceLocator(projectRoot, [
    ...sourceRoots,
    ...(manifest.testSourceRoots ?? []),
    ...(manifest.kotlinSourceRoots ?? []),
    ...(manifest.kotlinTestSourceRoots ?? []),
  ]);
  return (className, fileName) => sourceFileOf(locate, className, fileName);
}

const DEMO_SEGMENT =
  /^(?:(?:[\w.]+-)?(?:smoke-?tests?|samples?|examples?|demos?)|docs|documentation)$/iu;

export function isDemoModule(modulePath: string | undefined): boolean {
  return (modulePath ?? '')
    .replaceAll('\\', '/')
    .split('/')
    .some((segment) => DEMO_SEGMENT.test(segment));
}

type SpringArchContext = Pick<
  ModuleContext,
  'projectRoot' | 'reportRoot' | 'sourceRoots' | 'manifest' | 'classLimits' | 'featureLayout'
>;

export function springArchFindings(context: SpringArchContext): JavaFinding[] {
  const { manifest, classLimits } = context;
  if (manifest['springArch'] !== true) {
    return [];
  }
  const { exceptions = [], modulePath } = classLimits;
  const matches = exceptionMatcher(exceptions);
  const resolvePath = pathResolver(context);
  return readSpringArchFindings(context.reportRoot, {
    resolvePath,
    isGeneratedTarget: (className: string) => {
      const file = resolvePath(className, undefined);
      return file !== undefined && isGeneratedSourcePath(context.projectRoot, file);
    },
    spring: manifest['spring'] === true,
    demoModule: isDemoModule(modulePath),
    isFeatureFace: featureFaceMatcher(context.featureLayout),
    isExcepted: (rule, file) => file !== undefined && matches(rule, inModule(modulePath, file)),
  });
}

function archunitReportText(archunitRoot: string, name: string): string {
  const report = insideFolder(archunitRoot, name, 'ArchUnit report');
  const real = realpathSync(report);
  if (!real.startsWith(realpathSync(archunitRoot) + path.sep)) {
    throw new Error(`ArchUnit report ${name} is outside ${archunitRoot}.`);
  }
  return readFileSync(real, 'utf8');
}

export function archunitFindings(
  context: Pick<ModuleContext, 'projectRoot' | 'reportRoot' | 'sourceRoots' | 'manifest'>,
): JavaFinding[] {
  const archunitRoot = path.join(context.reportRoot, 'archunit');
  const archunitReports = existsSync(archunitRoot)
    ? readdirSync(archunitRoot)
        .filter((name) => name.endsWith('.xml'))
        .sort()
    : [];
  const resolvePath = pathResolver(context);
  const publicUser = publicUserFinder(context.projectRoot, (className) =>
    resolvePath(className, undefined),
  );
  return archunitReports.flatMap(
    (name) =>
      ingestArchunit(archunitReportText(archunitRoot, name), { resolvePath, publicUser }).findings,
  );
}
