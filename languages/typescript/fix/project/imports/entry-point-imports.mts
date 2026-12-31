import { layoutOf, withProject } from '../model/project-model.mts';
import { moduleReferences } from '../model/module-references.mts';
import { escapeRegExp } from '../../../../../shared/paths/glob.mts';
import type { FixContext, Project, ProjectPlan, ProjectRecipe } from '../typed/project-types.mts';
import { graphFindings } from '../../../adapters/dependency-graph/engine-graph/graph-findings.mts';
import { fieldOf, textOf } from '../../../../../shared/values/readers.mts';
import { layoutFeatures } from '../../../preset/architecture/strict-layout.mts';
import { projectGraph } from '../model/project-graph.mts';
import type { PlanResult } from '../typed/reuse-views.mts';
import { importLine, retargetEdits } from './retarget.mts';
import type { RetargetItem } from './retarget.mts';

const ENTRY_EXTENSIONS = ['ts', 'tsx', 'mts', 'cts', 'js', 'jsx', 'mjs', 'cjs'];
const ENTRY_POINTS = 'entry-points';
const BYPASS = /^Import (?<target>.+) through (?<entry>.+) \((?:runtime|type-only)\)/u;
const PUBLIC_BYPASS = 'public-alternative-bypass';
const INDEX_ONLY = 'feature-internals-only-through-index';
const CODE_FILE = String.raw`\.[cm]?[jt]sx?$`;

type Item = Omit<RetargetItem, 'touched' | 'graph'>;

function planAll(
  context: FixContext,
  {
    rule,
    tool,
    items,
  }: { readonly rule: string; readonly tool: string; readonly items: (project: Project) => Item[] },
): ProjectPlan {
  const { fixes, notes }: PlanResult = { fixes: [], notes: [] };
  const touched = new Set<string>();
  return withProject(context, (project) => {
    const graph = projectGraph(project);
    for (const item of items(project)) {
      const planned = retargetEdits(context, project, { ...item, touched, graph });
      if (planned.touches !== undefined) {
        touched.add(planned.touches);
      }
      const line = importLine(project, item.from, item.target);
      if (planned.edits !== undefined) {
        fixes.push({ finding: { tool, rule, path: item.from, line }, edits: planned.edits });
      } else if (planned.declined !== undefined) {
        notes.push(`--fix left ${item.from}:${String(line)} ${rule}: ${planned.declined}`);
      }
    }
    return { fixes, notes };
  });
}

function bypassItems(context: FixContext, project: Project): Item[] {
  const { files, inputs, projectRoot } = context;
  const changed = new Set(files.map(({ path: name }) => name));
  return graphFindings(
    projectGraph(project),
    { projectRoot, policy: inputs?.headPolicy },
    ENTRY_POINTS,
  )
    .flatMap((finding) => {
      const { target, entry } = BYPASS.exec(textOf(fieldOf(finding, 'message')))?.groups ?? {};
      return target === undefined || entry === undefined
        ? []
        : [{ from: textOf(fieldOf(finding, 'path')), target, entry }];
    })
    .filter(({ from }) => changed.has(from) && !inputs?.isExcepted?.(PUBLIC_BYPASS, from));
}

export const publicAlternativeBypassRecipe: ProjectRecipe = {
  id: 'typescript-public-alternative-bypass',
  rules: [{ tool: ENTRY_POINTS, rule: PUBLIC_BYPASS }],
  presets: ['typescript', 'javascript'],
  scope: 'project',
  safety: 'review',
  plan: (context) =>
    planAll(context, {
      tool: ENTRY_POINTS,
      rule: PUBLIC_BYPASS,
      items: (project) => bypassItems(context, project),
    }),
};

function featureEntry(project: Project, target: string): string | undefined {
  const directory = target.replace(new RegExp(`(${layoutFeatures().feature}/).*$`, 'u'), '$1');
  return ENTRY_EXTENSIONS.map((extension) => `${directory}index.${extension}`).find((name) =>
    project.has(name),
  );
}

function internalItems(context: FixContext, project: Project): Item[] {
  const layout = layoutOf(context.inputs);
  const root = new RegExp(`(?:^|/)(?:${layout.sourceRoots.map(escapeRegExp).join('|')})/`, 'u');
  const features = layoutFeatures();
  const featureRoot = new RegExp(features.featureRoot, 'u');
  const internal = new RegExp(`${features.featureRoot}/[^/]+/(?!index${CODE_FILE})`, 'u');
  return context.files.flatMap(({ path: from }) => {
    const isImporter = root.test(from) && !featureRoot.test(from);
    if (!isImporter || context.inputs?.isExcepted?.(INDEX_ONLY, from)) {
      return [];
    }
    const targets = moduleReferences(project.sourceFile(from))
      .filter(({ kind }) => kind === 'import' || kind === 'export')
      .map(({ specifier }) => project.resolve(String(specifier), from))
      .flatMap((target) => (target !== undefined && internal.test(target) ? [target] : []));
    return [...new Set(targets)].flatMap((target) => {
      const entry = featureEntry(project, target);
      return entry === undefined ? [] : [{ from, target, entry }];
    });
  });
}

export const featureInternalsOnlyThroughIndexRecipe: ProjectRecipe = {
  id: 'typescript-feature-internals-only-through-index',
  rules: [{ tool: 'dependency-architecture', rule: INDEX_ONLY }],
  presets: ['typescript', 'javascript'],
  scope: 'project',
  safety: 'review',
  plan: (context) =>
    planAll(context, {
      tool: 'dependency-architecture',
      rule: INDEX_ONLY,
      items: (project) => internalItems(context, project),
    }),
};
