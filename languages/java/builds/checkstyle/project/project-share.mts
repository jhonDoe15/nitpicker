import { readFileSync } from 'node:fs';
import {
  childrenNamed,
  parseXml,
  type XmlElement,
} from '../../../../../shared/ingest/report-records.mts';
import { isFile } from '../../../../../shared/filesystem.mts';
import {
  checkstyleConfigText,
  simpleName,
} from '../../../adapters/tool-config/checkstyle/checkstyle-layers.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import { withoutSuppressedChecks } from '../checkstyle-config.mts';
import {
  containersIn,
  isShippedModule,
  moduleKey,
  placedTexts,
  withModules,
} from './config-modules.mts';
import { filteredByAny, type RowTest } from './project-filters.mts';

export type ProjectLayer = {
  readonly suppressions: string;
  readonly configFolder: string;
};
type ProjectConfig = ProjectLayer & {
  readonly config: string;
  readonly answered: string;
};
type ProjectShare = {
  readonly engine: string;
  readonly checkstyle: string | undefined;
  readonly isSuppressed: RowTest;
  readonly leftCount: number;
};

const FILTER = /(?:Filter|Holder)$/u;
const JAVADOC = /Javadoc|Atclause|BlockTag|MissingDeprecated|UnusedImports/u;
const HARMLESS_SETTINGS: Readonly<Record<string, RegExp>> = {
  severity: /^(?:error|warning)$/u,
  haltOnException: /^(?:true|false)$/u,
  localeLanguage: /^en$/u,
  fileExtensions: /(?:^|[\s,.])java(?:$|[\s,])/u,
};

function isFilter(module: XmlElement): boolean {
  return FILTER.test(simpleName(module));
}

function readsJavadoc(module: XmlElement): boolean {
  return JAVADOC.test(simpleName(module)) || !isShippedModule(module);
}

function settingText({ attrs }: XmlElement): string {
  return JSON.stringify([attrs['name'], attrs['value']]);
}

function settingsOf(root: XmlElement): XmlElement[] {
  return containersIn(root).flatMap((container) => childrenNamed(container, 'property'));
}

function hasKnownSettings(project: XmlElement, answered: XmlElement): boolean {
  const known = new Set(settingsOf(answered).map(settingText));
  return settingsOf(project).every(
    (setting) =>
      known.has(settingText(setting)) ||
      HARMLESS_SETTINGS[textOf(setting.attrs['name'])]?.test(textOf(setting.attrs['value'])) ===
        true,
  );
}

function leftModules(project: XmlElement, answered: XmlElement): Set<XmlElement> {
  const known = new Set(placedTexts(answered).values());
  const placed = [...placedTexts(project)].filter(([module]) => !isFilter(module));
  const checks = placed.map(([module]) => module);
  const changed = placed.filter(([, text]) => !known.has(text)).map(([module]) => module);
  const keys = new Set(changed.map(moduleKey));
  const isJavadocLeft = changed.some(readsJavadoc);
  return new Set(
    checks.filter(
      (module) => keys.has(moduleKey(module)) || (isJavadocLeft && readsJavadoc(module)),
    ),
  );
}

export function projectLayer({
  suppressions = '',
  configFolder = '',
}: Partial<ProjectLayer>): ProjectLayer | undefined {
  return configFolder === '' || !isFile(suppressions)
    ? undefined
    : { suppressions: readFileSync(suppressions, 'utf8'), configFolder };
}

export function projectShare({
  config,
  answered: answeredText,
  suppressions,
  configFolder,
}: ProjectConfig): ProjectShare | undefined {
  const project = parseXml(withoutSuppressedChecks(config, suppressions));
  const answered = parseXml(answeredText);
  const known = new Set(placedTexts(answered).values());
  const added = [...placedTexts(project)].flatMap(([module, text]) =>
    isFilter(module) && !known.has(text) ? [module] : [],
  );
  const isSuppressed = added.every((module) => project.children.includes(module))
    ? filteredByAny(added, configFolder)
    : undefined;
  if (isSuppressed === undefined || !hasKnownSettings(project, answered)) {
    return undefined;
  }
  const left = leftModules(project, answered);
  return {
    engine: checkstyleConfigText(withModules(project, (module) => !left.has(module))),
    checkstyle:
      left.size === 0
        ? undefined
        : checkstyleConfigText(
            withModules(project, (module) => isFilter(module) || left.has(module)),
          ),
    isSuppressed,
    leftCount: left.size,
  };
}
