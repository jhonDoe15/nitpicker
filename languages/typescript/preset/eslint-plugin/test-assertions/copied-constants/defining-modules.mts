import { resolvedFile } from './copied-constants-views.mts';
import { DEFAULT_EXPORT } from '../../../syntax/exported-components.mts';
import {
  MAX_REEXPORT_DEPTH,
  isProductionModule,
  parsedModule,
  type ParsedModule,
  type Reexport,
} from './exported-constants.mts';
import { appendAll } from '../../../../../../shared/lists/lists.mts';

type Start = { readonly file: string; readonly name: string };
type Options = { readonly root: string };

function localName(reexport: Reexport, name: string): string | undefined {
  if (reexport.names === undefined) {
    return name === DEFAULT_EXPORT ? undefined : name;
  }
  return reexport.names.find(({ exported }) => exported === name)?.local;
}

function reexportedFrom(module: ParsedModule, { file, name }: Start): Start[] {
  return module.reexports.flatMap((reexport) => {
    const target = resolvedFile(reexport.specifier, file);
    const local = localName(reexport, name);
    return target !== undefined && local !== undefined ? [{ file: target, name: local }] : [];
  });
}

function definingFiles(start: Start, options: Options): string[] {
  const found: string[] = [];
  const pending = [{ ...start, depth: 0 }];
  for (const { file, name, depth } of pending) {
    if (depth > MAX_REEXPORT_DEPTH || !isProductionModule(file, options.root)) {
      continue;
    }
    const module = parsedModule(file);
    if (module.defined.has(name)) {
      found.push(file);
      continue;
    }
    appendAll(
      pending,
      reexportedFrom(module, { file, name }).map((next) => ({
        ...next,
        depth: depth + 1,
      })),
    );
  }
  return found;
}

export function definingModules(
  file: string,
  names: Iterable<string>,
  options: Options,
): Set<string> {
  return new Set([...names].flatMap((name) => definingFiles({ file, name }, options)));
}
