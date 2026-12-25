import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { KnipConfig, ToolLayout } from '../../preset/typed/tool-config/tool-config-types.mts';
import { fieldsOf, listOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';
import type { ToolSettings } from '../../preset/typed/head-policy-types.mts';
import { snapshotOf } from '../../../../core/fix/engine/edits/snapshot.mts';
import {
  PACKAGE_ROOT,
  resolveTool as untypedResolveTool,
} from '../../../../core/tooling/tool-resolution.mts';
import { realTemporaryDirectory as untypedRealTemporaryDirectory } from '../../../../core/tooling/temporary-files.mts';
import type {
  FixEdit,
  FixFile,
  FixSettings,
  FixStep,
} from '../../../../core/fix/typed/fix-types.mts';
import { knipConfigFile } from '../../adapters/quality-areas/knip/knip-run.mts';
import { layeredKnipConfig } from '../../adapters/quality-areas/knip/knip-layers.mts';
import { loadedPackages } from '../../adapters/quality-areas/knip/entries/loaded/loaded-packages.mts';
import type { LoadingLayout } from '../../adapters/quality-areas/knip/entries/loaded/project-code.mts';
import { spawnedEntryFiles } from '../../adapters/dependency-graph/spawned-entries.mts';
import { KNIP_TOOL } from '../../preset/project-tools/project-config-files.mts';
import { projectToolLayer as untypedProjectToolLayer } from '../../preset/project-tools/project-tool-policy.mts';
import { layoutKnipConfig } from '../../preset/project-configs/typescript/layout-rewrites.mts';
import { guardDeletions as untypedGuardDeletions } from '../project/dead-files/dead-file-guard.mts';
import { PACKAGE_MANIFEST_PATH } from '../../../../shared/patterns/file-patterns.mts';
import {
  containedPath,
  fixerError,
  formatNotes,
  readBytes,
  runFixCommand,
  type Bytes,
} from '../../../../core/fix/typed/views/fix-views.mts';
import { copyProject as untypedCopyProject } from './project-copy.mts';
import { exceptedDependencies } from './kept-dependencies.mts';
import { knipFixTypes as untypedKnipFixTypes } from './knip-fix-types.mts';

type Planned = { readonly name: string; readonly edit: FixEdit; readonly deleted: boolean };
type FixPlan = { readonly fixTypes: readonly string[]; readonly kept: readonly string[] };
type KnipLayer = Parameters<typeof layeredKnipConfig>[1];

export type KnipFixSettings = FixSettings & {
  readonly layout: ToolLayout & LoadingLayout;
  readonly knipSettings: ToolSettings | undefined;
  readonly policyEnvironment: NodeJS.ProcessEnv;
};

const resolveKnip: (
  name: string,
  options: { readonly bin: string; readonly packageRoot?: string },
) => { readonly binPath: string | undefined } = untypedResolveTool;
const realTemporaryDirectory: () => string = untypedRealTemporaryDirectory;
const projectToolLayer: (
  tool: string,
  settings: ToolSettings | undefined,
) => KnipLayer | undefined = untypedProjectToolLayer;
const guardDeletions: (
  projectRoot: string,
  planned: readonly Planned[],
) => { readonly planned: readonly Planned[]; readonly notes: readonly string[] } =
  untypedGuardDeletions;
const copyProject: (projectRoot: string, target: string) => void = untypedCopyProject;
const knipFixTypes: (selectedRules: readonly string[]) => readonly string[] = untypedKnipFixTypes;

const TOOL = 'knip --fix';
const DEPENDENCIES = 'dependencies';
const NOTHING_FIXED: FixStep = { toolErrors: [], notes: [] };
const DEFAULTS = 'languages/typescript/preset/defaults/knip.json';

function defaultKnipConfig(): KnipConfig {
  const fields = fieldsOf(parseJson(readFileSync(path.join(PACKAGE_ROOT, DEFAULTS), 'utf8')));
  return {
    ...fields,
    entry: textsOf(fields['entry']),
    project: textsOf(fields['project']),
    ignore: textsOf(fields['ignore']),
  };
}

function knipConfig(settings: KnipFixSettings, kept: readonly string[]) {
  const base = layoutKnipConfig(defaultKnipConfig(), settings.layout);
  const withEntries = {
    ...base,
    entry: [...textsOf(base['entry']), ...spawnedEntryFiles(settings.projectRoot)],
    ignoreDependencies: [...listOf(base['ignoreDependencies']), ...kept],
  };
  return layeredKnipConfig(withEntries, projectToolLayer(KNIP_TOOL, settings.knipSettings));
}

export function knipArguments(
  configPath: string,
  fixTypes: readonly string[],
  resolve: typeof resolveKnip = resolveKnip,
): string[] {
  const { binPath } = resolve('knip', { bin: 'bin/knip.js' });
  if (binPath === undefined) {
    throw new Error('knip is not installed');
  }
  return [
    binPath,
    '--config',
    configPath,
    '--fix',
    '--fix-type',
    fixTypes.join(','),
    ...(fixTypes.includes('files') ? ['--allow-remove-files'] : []),
    '--no-progress',
    '--reporter',
    'json',
  ];
}

function fixPlan(settings: KnipFixSettings, files: readonly FixFile[]): FixPlan {
  const fixTypes = knipFixTypes(settings.selectedRules);
  if (!fixTypes.includes(DEPENDENCIES)) {
    return { fixTypes, kept: [] };
  }
  const manifests = files
    .map((file) => file.path)
    .filter((file) => PACKAGE_MANIFEST_PATH.test(file));
  const project = { projectRoot: settings.projectRoot, environment: process.env };
  const loaded = manifests.length === 0 ? undefined : loadedPackages(project, settings.layout);
  return loaded === undefined
    ? { fixTypes: fixTypes.filter((type) => type !== DEPENDENCIES), kept: [] }
    : {
        fixTypes,
        kept: [
          ...loaded.flatMap(({ packages }) => packages),
          ...exceptedDependencies(settings.projectRoot, manifests, settings.headPolicy),
        ],
      };
}

function runKnipOnCopy(
  settings: KnipFixSettings,
  { fixTypes, kept }: FixPlan,
  copyRoot: string,
): void {
  copyProject(settings.projectRoot, copyRoot);
  const config = knipConfigFile(copyRoot, knipConfig(settings, kept));
  writeFileSync(config.path, config.text);
  runFixCommand({
    operation: 'knip-fix',
    command: process.execPath,
    args: knipArguments(config.path, fixTypes),
    cwd: copyRoot,
    acceptedStatuses: [0, 1],
    environment: settings.policyEnvironment,
    input: undefined,
    executeFixCommand: settings.executeFixCommand,
  });
  rmSync(config.path, { force: true });
}

function keepsTrailingNewline(original: string, text: string): string {
  const hadNewline = original.endsWith('\n');
  if (hadNewline === text.endsWith('\n')) {
    return text;
  }
  return hadNewline ? `${text}\n` : text.replace(/\r?\n$/u, '');
}

function plannedEdits(copyRoot: string, before: Bytes): Planned[] {
  return [...before].flatMap(([name, bytes]): Planned[] => {
    const copy = containedPath(copyRoot, name);
    if (!existsSync(copy)) {
      return [{ name, edit: { type: 'delete', path: name }, deleted: true }];
    }
    const original = bytes.toString('utf8');
    const text = keepsTrailingNewline(original, readFileSync(copy, 'utf8'));
    return text === original
      ? []
      : [{ name, edit: { type: 'write', path: name, text }, deleted: false }];
  });
}

function writePlanned(settings: KnipFixSettings, before: Bytes, planned: readonly Planned[]) {
  const snapshot = snapshotOf(before);
  const { applied, changedMeanwhile, errors } = settings.writer.apply(
    snapshot,
    planned.map(({ name, edit }) => ({ name, fix: { edits: [edit] } })),
    TOOL,
  );
  const written = new Set(applied.map(({ name }) => name));
  const deleted = planned.filter(({ name, deleted: gone }) => gone && written.has(name));
  return {
    rewritten: planned
      .filter(({ name, deleted: gone }) => !gone && written.has(name))
      .map(({ name }) => name),
    deleted: deleted.map(({ name }) => name),
    changedMeanwhile,
    unwritable: errors,
  };
}

export function knipFixStep(settings: KnipFixSettings, files: readonly FixFile[]): FixStep {
  if (files.length === 0 || knipFixTypes(settings.selectedRules).length === 0) {
    return NOTHING_FIXED;
  }
  const before = readBytes(settings.projectRoot, files);
  const copyRoot = mkdtempSync(path.join(realTemporaryDirectory(), 'nitpicker-knip-fix-'));
  try {
    const plan = fixPlan(settings, files);
    if (plan.fixTypes.length === 0) {
      return NOTHING_FIXED;
    }
    runKnipOnCopy(settings, plan, copyRoot);
    const guarded = guardDeletions(settings.projectRoot, plannedEdits(copyRoot, before));
    const written = writePlanned(settings, before, guarded.planned);
    return {
      toolErrors: [],
      notes: [
        ...formatNotes(TOOL, {
          rewritten: written.rewritten,
          changedMeanwhile: written.changedMeanwhile,
          unwritable: written.unwritable,
          unformattable: [],
          keptAsIs: [],
        }),
        ...written.deleted.map((name) => `${TOOL} deleted ${name}`),
        ...guarded.notes,
      ],
    };
  } catch (error) {
    return { toolErrors: [fixerError('knip-fix', error)], notes: [] };
  } finally {
    rmSync(copyRoot, { force: true, recursive: true });
  }
}
