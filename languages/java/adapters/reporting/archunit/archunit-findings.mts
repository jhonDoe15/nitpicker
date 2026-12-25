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
import { callUntyped } from '../../typed/java-values.mts';
import { insideFolder } from '../../../../../shared/paths/contained-path.mts';
import {
  fieldOf,
  listOf,
  optionalText,
  textOf,
  textsOf,
} from '../../../../../shared/values/readers.mts';

type ReportContext = Readonly<Record<string, unknown>> & {
  readonly projectRoot: string;
  readonly reportRoot: string;
};

function classLocator(context: ReportContext): unknown {
  const { manifest } = context;
  return callUntyped(sourceLocator, context.projectRoot, [
    ...textsOf(context['sourceRoots']),
    ...textsOf(fieldOf(manifest, 'testSourceRoots')),
    ...textsOf(fieldOf(manifest, 'kotlinSourceRoots')),
    ...textsOf(fieldOf(manifest, 'kotlinTestSourceRoots')),
  ]);
}

const DEMO_SEGMENT =
  /^(?:(?:[\w.]+-)?(?:smoke-?tests?|samples?|examples?|demos?)|docs|documentation)$/iu;

export function isDemoModule(modulePath: string | undefined): boolean {
  return (modulePath ?? '')
    .replaceAll('\\', '/')
    .split('/')
    .some((segment) => DEMO_SEGMENT.test(segment));
}

function pathResolver(locate: unknown): (className: unknown, fileName: unknown) => unknown {
  return (className, fileName) => callUntyped(sourceFileOf, locate, className, fileName);
}

export function springArchFindings(context: ReportContext): unknown {
  const { manifest, classLimits } = context;
  if (fieldOf(manifest, 'springArch') !== true) {
    return [];
  }
  const matches = callUntyped(exceptionMatcher, fieldOf(classLimits, 'exceptions') ?? []);
  const modulePath = fieldOf(classLimits, 'modulePath');
  const resolvePath = pathResolver(classLocator(context));
  return callUntyped(readSpringArchFindings, context.reportRoot, {
    resolvePath,
    isGeneratedTarget: (className: string) => {
      const file = resolvePath(className, undefined);
      return typeof file === 'string' && isGeneratedSourcePath(context.projectRoot, file);
    },
    spring: fieldOf(manifest, 'spring') === true,
    demoModule: isDemoModule(optionalText(modulePath)),
    isFeatureFace: callUntyped(featureFaceMatcher, context['featureLayout']),
    isExcepted: (rule: unknown, file: unknown) =>
      file !== undefined &&
      callUntyped(matches, rule, inModule(optionalText(modulePath), textOf(file))) === true,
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

export function archunitFindings(context: ReportContext): unknown[] {
  const archunitRoot = path.join(context.reportRoot, 'archunit');
  const archunitReports = existsSync(archunitRoot)
    ? readdirSync(archunitRoot)
        .filter((name) => name.endsWith('.xml'))
        .sort()
    : [];
  const resolvePath = pathResolver(classLocator(context));
  const publicUser = publicUserFinder(context.projectRoot, (className) =>
    optionalText(resolvePath(className, undefined)),
  );
  return archunitReports.flatMap((name) =>
    listOf(
      fieldOf(
        callUntyped(ingestArchunit, archunitReportText(archunitRoot, name), {
          resolvePath,
          publicUser,
        }),
        'findings',
      ),
    ),
  );
}
