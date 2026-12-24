import {
  childrenNamed,
  parseXml,
  type XmlElement,
} from '../../../../../shared/ingest/report-records.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import { simpleName } from '../../../adapters/tool-config/checkstyle/checkstyle-layers.mts';

const CONTAINERS: ReadonlySet<string> = new Set(['Checker', 'TreeWalker']);
const ENFORCED_SEVERITY = new Set(['error', 'warning']);
const SEVERITY = 'severity';
const CHECKSTYLE_PACKAGE = 'com.puppycrawl.tools.checkstyle.';

export function isShippedModule({ attrs }: XmlElement): boolean {
  const name = textOf(attrs['name']);
  return !name.includes('.') || name.startsWith(CHECKSTYLE_PACKAGE);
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

function moduleText(module: XmlElement): string {
  const attributes =
    module.name === 'module'
      ? [['name', simpleName(module)]]
      : Object.entries(module.attrs).toSorted(([left], [right]) => (left < right ? -1 : 1));
  const children = module.children.filter((child) => !isEnforcedSeverity(child)).map(moduleText);
  return JSON.stringify([module.name, attributes, children.toSorted()]);
}

export function containersIn(root: XmlElement): XmlElement[] {
  return [
    root,
    ...childrenNamed(root, 'module')
      .filter((module) => CONTAINERS.has(simpleName(module)))
      .flatMap(containersIn),
  ];
}

export function modulesIn(root: XmlElement): XmlElement[] {
  return [...placedTexts(root).keys()];
}

export function placedTexts(root: XmlElement): Map<XmlElement, string> {
  return new Map(
    containersIn(root).flatMap((container) =>
      childrenNamed(container, 'module')
        .filter((module) => !CONTAINERS.has(simpleName(module)))
        .map((module): [XmlElement, string] => [
          module,
          JSON.stringify([simpleName(container), moduleText(module)]),
        ]),
    ),
  );
}

export function withModules(root: XmlElement, keep: (module: XmlElement) => boolean): XmlElement {
  return {
    ...root,
    children: root.children.flatMap((child) => {
      if (child.name !== 'module') {
        return [child];
      }
      if (CONTAINERS.has(simpleName(child))) {
        return [withModules(child, keep)];
      }
      return keep(child) ? [child] : [];
    }),
  };
}

export function sourceKey(source: string): string {
  return source.replace(/^[^#]*\./u, '').replace(/Check(?=#|$)/u, '');
}

export function configKeys(config: string): Set<string> {
  return new Set(modulesIn(parseXml(config)).map(moduleKey));
}
