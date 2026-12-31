import { existsSync, readFileSync } from 'node:fs';
import { fieldOf, optionalText, parseJson, textsOf } from '../../../../shared/values/readers.mts';
import type { Finding } from '../../../../shared/values/findings.mts';
import type { JavaFinding, JavaPolicy } from '../typed/java-values.mts';
import { sharedFactFindings } from '../../../../shared/rules/facts/evaluate.mts';
import { uniqueFindings } from '../../../../shared/rules/reuse/reuse-finding.mts';
import { jvmStatedValueFindings } from './jvm-stated-values.mts';
import { pathInside, projectSourceFiles as sourceFilesOf } from '../review-rules/java-sources.mts';
import {
  engineReuse,
  SHARED_USAGE_RULES,
  UNIT_RULES,
  type EngineReuse,
  type ListedSource,
} from './units/engine-reuse.mts';
import { javaUnitFacts } from './units/java-units.mts';
import { isGeneratedJvm } from '../generated/generated-sources.mts';
import { entryPointFindings } from './kotlin/entry-points.mts';
import type { ReuseOptions, ReusePart, ReuseProject } from './jvm-reuse-types.mts';

const REUSE_TOOL = 'structure';
const COUPLING_TOOL = 'coupling';

function listedSources(
  projectRoot: string,
  { projects, kotlin = false, policy = {} }: ReuseOptions,
): ListedSource[] {
  const found = sourceFilesOf(projectRoot, {
    projects,
    kotlin,
    exclude: textsOf(policy.exclude),
    test: false,
  });
  return Array.from(found, ([file, project]) => ({
    file,
    module: optionalText(fieldOf(project, 'qualifier')) ?? '',
  })).filter(
    ({ file }) => policy.analyzeGeneratedSources === true || !isGeneratedJvm(projectRoot, file),
  );
}

export function publishedOf(reportRoot: string | undefined): boolean {
  if (reportRoot === undefined) {
    return false;
  }
  const manifest = pathInside(reportRoot, 'manifest.json');
  return (
    existsSync(manifest) && fieldOf(parseJson(readFileSync(manifest, 'utf8')), 'published') === true
  );
}

function isPublished(project: ReuseProject): boolean {
  const published = fieldOf(project, 'published');
  return typeof published === 'boolean' ? published : publishedOf(project.reportRoot);
}

function baselineOf({ baseline, baselineRoot, baselineMovesFile }: JavaPolicy) {
  return fieldOf(baseline, 'snapshot') === 'head' && baselineRoot !== undefined
    ? { root: baselineRoot, movesFile: baselineMovesFile }
    : undefined;
}

function unitFindings(
  projectRoot: string,
  files: readonly string[],
  { answer, options }: { readonly answer: EngineReuse; readonly options: ReuseOptions },
): Finding[] {
  const nearDuplicateUnits = javaUnitFacts(projectRoot, files, answer);
  return sharedFactFindings(
    { nearDuplicateUnits },
    {
      language: options.kotlin === true ? 'kotlin' : 'java',
      analyzerName: REUSE_TOOL,
      rules: UNIT_RULES,
      policy: { exceptions: options.policy?.exceptions ?? [] },
    },
  );
}

/**
 * The findings about reuse in the project's Java and Kotlin files, and what the rules about shared
 * code need of them. The engine reads the files; without its answer only the stated values are checked.
 */
export function readReusePart(projectRoot: string, options: ReuseOptions): ReusePart {
  const { projects, kotlin = false, policy = {} } = options;
  const sources = listedSources(projectRoot, options);
  const packages = projects.map((project) => ({
    root: project.qualifier ?? '',
    published: isPublished(project),
  }));
  const exceptions = policy.exceptions ?? [];
  const stated = jvmStatedValueFindings(projectRoot, kotlin ? [] : sources, policy);
  const answer = engineReuse(projectRoot, {
    files: sources,
    packages,
    exceptions,
    baseline: baselineOf(policy),
  });
  if (answer === undefined) {
    return {
      findings: stated,
      entryFindings: [],
      usage: { modules: [], packages, imports: [] },
    };
  }
  const usage = { modules: answer.modules, packages, imports: answer.imports };
  const files = sources.map(({ file }) => file);
  const ofUnits = unitFindings(projectRoot, files, { answer, options });
  return {
    findings: [...stated, ...uniqueFindings([...answer.findings, ...ofUnits])],
    entryFindings: kotlin ? entryPointFindings(usage, exceptions) : [],
    usage,
  };
}

export function withSharedUsage(
  { findings, entryFindings, usage }: ReusePart,
  { kotlin = false, policy = {} }: Omit<ReuseOptions, 'projects'>,
): { findings: JavaFinding[]; imports: unknown } {
  const layout = policy.layout === undefined ? {} : { layout: policy.layout };
  const shared = sharedFactFindings(usage, {
    language: kotlin ? 'kotlin' : 'java',
    analyzerName: COUPLING_TOOL,
    rules: SHARED_USAGE_RULES,
    policy: { exceptions: policy.exceptions ?? [], ...layout },
  });
  return { findings: [...findings, ...shared, ...entryFindings], imports: usage.imports };
}
