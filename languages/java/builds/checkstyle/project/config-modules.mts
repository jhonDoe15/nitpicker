import {
  childrenNamed,
  parseXml,
  type XmlElement,
} from '../../../../../shared/ingest/report-records.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import { simpleName } from '../../../adapters/tool-config/checkstyle/checkstyle-layers.mts';

const MODULE = 'module';
const CONTAINERS: ReadonlySet<string> = new Set(['Checker', 'TreeWalker']);
const ENFORCED_SEVERITY = new Set(['error', 'warning']);
const SEVERITY = 'severity';
const CHECKSTYLE_PACKAGE = 'com.puppycrawl.tools.checkstyle.';

export function isShippedModule({ attrs }: XmlElement): boolean {
  const name = textOf(attrs['name']);
  return !name.includes('.') || name.startsWith(CHECKSTYLE_PACKAGE);
}

function checkName(module: XmlElement): string {
  const name = textOf(module.attrs['name']);
  const isMisnamed = name.startsWith(`${CHECKSTYLE_PACKAGE}checks.`) && !name.endsWith('Check');
  return isShippedModule(module) && !isMisnamed ? simpleName(module) : name;
}

export function propertyOf(module: XmlElement, name: string): string | undefined {
  return childrenNamed(module, 'property').findLast(({ attrs }) => attrs['name'] === name)?.attrs[
    'value'
  ];
}

export function moduleKey(module: XmlElement): string {
  const id = propertyOf(module, 'id');
  return id === undefined ? simpleName(module) : `${simpleName(module)}#${id}`;
}

function isEnforcedSeverity({ name, attrs }: XmlElement): boolean {
  return (
    name === 'property' &&
    attrs['name'] === SEVERITY &&
    ENFORCED_SEVERITY.has(textOf(attrs['value']))
  );
}

function isContainer(child: XmlElement): boolean {
  return child.name === MODULE && CONTAINERS.has(simpleName(child));
}

function childText({ name, attrs, children }: XmlElement): string {
  const sorted = Object.entries(attrs).toSorted(([left], [right]) => (left < right ? -1 : 1));
  return JSON.stringify([name, sorted, children]);
}

function moduleText(module: XmlElement): string {
  const children = module.children.filter((child) => !isEnforcedSeverity(child)).map(childText);
  return JSON.stringify([checkName(module), children.toSorted()]);
}

export function containersIn(root: XmlElement): XmlElement[] {
  const containers = [root];
  for (const container of containers) {
    for (const child of container.children.filter(isContainer)) {
      containers.push(child);
    }
  }
  return containers;
}

export function modulesIn(root: XmlElement): XmlElement[] {
  return [...placedTexts(root).keys()];
}

export function placedTexts(root: XmlElement): Map<XmlElement, string> {
  return new Map(
    containersIn(root).flatMap((container) =>
      childrenNamed(container, MODULE)
        .filter((module) => !isContainer(module))
        .map((module): [XmlElement, string] => [
          module,
          JSON.stringify([simpleName(container), moduleText(module)]),
        ]),
    ),
  );
}

function withChildren(container: XmlElement, keep: (module: XmlElement) => boolean): XmlElement {
  return {
    ...container,
    children: container.children.filter(
      (child) => child.name !== MODULE || isContainer(child) || keep(child),
    ),
  };
}

export function withModules(root: XmlElement, keep: (module: XmlElement) => boolean): XmlElement {
  const kept = withChildren(root, keep);
  return {
    ...kept,
    children: kept.children.map((child) =>
      isContainer(child) ? withChildren(child, keep) : child,
    ),
  };
}

export function sourceKey(source: string): string {
  return source.replace(/^[^#]*\./u, '').replace(/Check(?=#|$)/u, '');
}

export function configKeys(config: string): Set<string> {
  return new Set(modulesIn(parseXml(config)).map(moduleKey));
}
