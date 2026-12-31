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
import { addedModule, type AddedModule } from './added-modules.mts';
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
  readonly added: readonly AddedModule[];
};

const FILTER = /(?:Filter|Holder)$/u;
const JAVADOC = /Javadoc|Atclause|BlockTag|MissingDeprecated|UnusedImports/u;
const JAVADOC_TEXT: ReadonlySet<string> = new Set(['JavadocStyle', 'JavadocType']);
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
  const name = simpleName(module);
  return !isShippedModule(module) || (JAVADOC.test(name) && !JAVADOC_TEXT.has(name));
}

function settingText({ attrs }: XmlElement): string {
  return JSON.stringify([attrs['name'], attrs['value']]);
}

function settingsOf(root: XmlElement): XmlElement[] {
  return containersIn(root).flatMap((container) => childrenNamed(container, 'property'));
}

function isInTreeWalker(root: XmlElement, module: XmlElement): boolean {
  return containersIn(root).some(
    (container) => simpleName(container) === 'TreeWalker' && container.children.includes(module),
  );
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

type Split = {
  readonly left: ReadonlySet<XmlElement>;
  readonly added: ReadonlyMap<XmlElement, AddedModule>;
};

function splitModules(project: XmlElement, answered: XmlElement): Split {
  const known = placedTexts(answered);
  const texts = new Set(known.values());
  const answeredKeys = new Set([...known.keys()].map(moduleKey));
  const placed = [...placedTexts(project)].filter(([module]) => !isFilter(module));
  const checks = placed.map(([module]) => module);
  const added = new Map<XmlElement, AddedModule>();
  const changed: XmlElement[] = [];
  for (const module of placed.filter(([, text]) => !texts.has(text)).map(([own]) => own)) {
    const asAdded = answeredKeys.has(moduleKey(module)) ? undefined : addedModule(module);
    if (asAdded === undefined || !isInTreeWalker(project, module)) {
      changed.push(module);
    } else {
      added.set(module, asAdded);
    }
  }
  const keys = new Set(changed.map(moduleKey));
  const isJavadocLeft = changed.some(readsJavadoc);
  const left = checks.filter(
    (module) => keys.has(moduleKey(module)) || (isJavadocLeft && readsJavadoc(module)),
  );
  return { left: new Set(left), added };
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
  const { left, added: engineAdded } = splitModules(project, answered);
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
    added: [...engineAdded].filter(([module]) => !left.has(module)).map(([, module]) => module),
  };
}
