import { mkdirSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';
import { kotlinTools } from './tools/kotlin-dependencies.mts';
import { textOf } from '../../../../shared/values/readers.mts';
import type { KotlinOptions, ProjectModule } from '../typed/kotlin-types.mts';
import type { SpawnSettings } from '../typed/module-run.mts';
import type { JavaEnvironment, JavaPolicy } from '../../adapters/typed/java-values.mts';
import type { PinnedTools } from '../../catalog/java-build.mts';
import type { DetektSettings, StyleFile } from '../../adapters/kotlin/typed/kotlin-tool-types.mts';
import { kotlinStyleFile, resolveKotlinTools } from '../../adapters/kotlin/kotlin-tools.mts';
import { writeDetektLists } from '../../adapters/kotlin/detekt/detekt-lists.mts';
import { kotlinFormatAdvice } from '../../adapters/kotlin/style/kotlin-format-advice.mts';
import { detektLayers, textConventions } from '../../adapters/kotlin/style/kotlin-style-files.mts';

export type KotlinSetup = {
  readonly options: KotlinOptions | undefined;
  readonly extraTools: ReturnType<typeof kotlinTools>;
};
type KotlinSetupRequest = SpawnSettings & {
  readonly projectRoot: string;
  readonly mavenRoot?: string;
  readonly policy: JavaPolicy;
  readonly modules: readonly Pick<ProjectModule, 'kotlin'>[];
  readonly effectivePom: string;
  readonly work: string;
  readonly pinned: PinnedTools;
  readonly maven: string | undefined;
  readonly environment: JavaEnvironment;
};
type OptionsRequest = Pick<
  KotlinSetupRequest,
  'projectRoot' | 'policy' | 'effectivePom' | 'work'
> & { readonly toolchains: KotlinOptions['toolchains'] };

const PSI_CLASSES = 'kotlin-psi-classes';
const LISTS_FILE = 'detekt-lists.yml';
const LAYER_FILES: Readonly<Record<string, string>> = {
  conventions: 'followed-conventions.yml',
  enforced: 'enforced-conventions.yml',
};
const NO_KOTLIN = { extraTools: [], options: undefined };

function detektSettings({
  tools,
  style,
  configRoot,
  work,
}: {
  readonly tools: DetektSettings;
  readonly style: StyleFile;
  readonly configRoot: string;
  readonly work: string;
}): Pick<KotlinOptions, 'detektLayers' | 'detektLists'> {
  const projectConfig =
    tools.detektConfig === undefined ? undefined : path.join(configRoot, tools.detektConfig);
  const layerTexts = { conventions: style.detektConventions, enforced: style.detektEnforced };
  const layers = detektLayers({
    conventionLayer: layerTexts.conventions,
    enforcedLayer: layerTexts.enforced,
    projectConfig,
    nitpickerFirst: tools.detektNitpickerFirst,
  });
  mkdirSync(work, { recursive: true });
  const files: Record<string, string | undefined> = { project: projectConfig };
  for (const [name, text] of Object.entries(layerTexts)) {
    if (text !== undefined) {
      const file = path.join(work, textOf(LAYER_FILES[name]));
      files[name] = file;
      writeFileSync(file, text);
    }
  }
  return {
    detektLayers: layers.map((name) => textOf(files[name])),
    detektLists:
      projectConfig === undefined
        ? undefined
        : writeDetektLists(configRoot, projectConfig, path.join(work, LISTS_FILE)),
  };
}

function resolveKotlinOptions({
  projectRoot,
  policy,
  effectivePom,
  work,
  toolchains,
}: OptionsRequest): KotlinOptions {
  const conventions = textConventions(policy.conventions);
  const tools = resolveKotlinTools(projectRoot, {
    formatter: policy.kotlinFormatter,
    detektConfig: policy.kotlinDetektConfig,
    snapshot: policy.snapshot,
    conventions,
    policyRoot: policy.policyRoot,
    toolPrecedence: policy.toolPrecedence,
    effectivePom,
    facts: policy['kotlinFacts'],
  });
  const style = kotlinStyleFile(tools, conventions) ?? {};
  return {
    projectRoot,
    toolchains,
    spawn: toolchains.spawn,
    timeoutMs: toolchains.timeoutMs,
    psiClasses: path.join(work, PSI_CLASSES),
    formatter: tools.formatter,
    ktfmtStyle: tools.ktfmtStyle,
    ktfmtMaxWidth: tools.ktfmtMaxWidth,
    ktfmtEditorconfig: tools.ktfmtEditorconfig,
    style,
    advice: kotlinFormatAdvice(tools),
    ...detektSettings({
      tools,
      style,
      configRoot: policy.policyRoot ?? projectRoot,
      work,
    }),
  };
}

export function kotlinSetup({
  projectRoot,
  mavenRoot = projectRoot,
  policy,
  modules,
  effectivePom,
  work,
  pinned,
  maven,
  environment,
  spawn,
  timeoutMs,
}: KotlinSetupRequest): KotlinSetup {
  if (policy.preset !== 'kotlin') {
    return NO_KOTLIN;
  }
  if (modules.every((module) => module.kotlin === undefined)) {
    throw new Error(
      'The kotlin preset needs a Maven project that applies kotlin-maven-plugin; this one does not. Use the java preset for its Java sources',
    );
  }
  const toolchains = {
    projectRoot: mavenRoot,
    maven,
    environment,
    home: homedir(),
    spawn,
    timeoutMs,
  };
  const options = resolveKotlinOptions({ projectRoot, policy, effectivePom, work, toolchains });
  return { options, extraTools: kotlinTools(pinned, options.formatter) };
}
