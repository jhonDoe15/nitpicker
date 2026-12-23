import { partsOf } from '../../../../../shared/rules/stability/test-support/library-project.mts';
import { byText } from '../../../../../shared/text-order/by-text.mts';
import type { ImportStatement, PythonModule } from '../typed/python-graph-types.mts';

const partsFor: (reference: string) => { feature?: string; part: string } = partsOf;

const PART_MODULES: Readonly<Record<string, string>> = {
  face: '',
  domain: '.domain.model',
  adapters: '.adapters.store',
};
const ROOT_MODULES: Readonly<Record<string, string>> = {
  shared: 'app.shared.ids',
  main: 'app.main',
};

function moduleOf(reference: string): string {
  const { feature, part } = partsFor(reference);
  return feature === undefined
    ? (ROOT_MODULES[part] ?? '')
    : `app.features.${feature}${PART_MODULES[part] ?? ''}`;
}

function packagesOf(name: string): string[] {
  const parts = name.split('.');
  return parts.slice(1).map((_, index) => parts.slice(0, index + 1).join('.'));
}

function fileOf(name: string, isPackage: boolean): string {
  return `src/${name.replaceAll('.', '/')}${isPackage ? '/__init__' : ''}.py`;
}

export function libraryModules(
  features: readonly string[],
  uses: readonly (readonly string[])[],
): { modules: PythonModule[]; imports: Record<string, ImportStatement[]> } {
  const named = [...new Set(uses.flat().map(moduleOf))];
  const featurePackages = new Set(features.map((feature) => moduleOf(`${feature}:face`)));
  const packages = new Set([...named.flatMap(packagesOf), ...featurePackages]);
  const modules = [...new Set([...packages, ...named])].sort(byText).map((name) => ({
    module: name,
    file: fileOf(name, packages.has(name)),
    isPackage: packages.has(name),
  }));
  const files = new Map(modules.map((entry) => [entry.module, entry.file]));
  const imports: Record<string, ImportStatement[]> = {};
  for (const [source = '', target = ''] of uses.map((pair) => pair.map(moduleOf))) {
    const cut = target.lastIndexOf('.');
    const statement = { level: 0, module: target.slice(0, cut), names: [target.slice(cut + 1)] };
    const file = files.get(source) ?? '';
    const found = imports[file];
    if (found === undefined) {
      imports[file] = [statement];
    } else {
      found.push(statement);
    }
  }
  return { modules, imports };
}
