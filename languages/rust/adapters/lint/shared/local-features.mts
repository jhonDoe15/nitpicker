import path from 'node:path';
import { fieldOf, textOf, textsOf } from '../../../../../shared/values/readers.mts';
import type { CargoPackage, CargoWorkspace } from '../../rust-types.mts';
import { sortedFeatures, type Alone, type Features } from './feature-groups.mts';

type FeatureInputs = NonNullable<CargoPackage['featureInputs']>;
type Request = {
  readonly name: string;
  readonly defaults: boolean;
  readonly features: readonly string[];
};

function localDependency(
  dependency: unknown,
  packages: ReadonlyMap<string, CargoPackage>,
): Request | undefined {
  const name = textOf(fieldOf(dependency, 'name'));
  const member = packages.get(name);
  const defaults = fieldOf(dependency, 'uses_default_features');
  if (
    member === undefined ||
    fieldOf(dependency, 'path') !== path.dirname(member.manifestPath) ||
    fieldOf(dependency, 'kind') !== null ||
    fieldOf(dependency, 'target') !== null ||
    fieldOf(dependency, 'optional') !== false ||
    typeof defaults !== 'boolean'
  ) {
    return undefined;
  }
  return { name, defaults, features: textsOf(fieldOf(dependency, 'features')) };
}

function enable(
  request: Request,
  features: Readonly<Record<string, unknown>>,
  active: Set<string>,
): boolean {
  const enabled = [...request.features];
  if (request.defaults && Object.hasOwn(features, 'default')) {
    enabled.push('default');
  }
  for (const feature of enabled) {
    if (active.has(feature)) {
      continue;
    }
    const implied = features[feature];
    if (!Array.isArray(implied)) {
      return false;
    }
    active.add(feature);
    for (const other of textsOf(implied)) {
      enabled.push(other);
    }
  }
  return true;
}

function supported(member: CargoPackage | undefined): CargoPackage['featureInputs'] {
  if (
    member === undefined ||
    /^\d/u.test(member.name) ||
    member.targets.some(({ kinds }) => kinds.includes('proc-macro'))
  ) {
    return undefined;
  }
  return member.featureInputs;
}

function addDependencies(
  inputs: FeatureInputs,
  packages: ReadonlyMap<string, CargoPackage>,
  pending: Request[],
): boolean {
  const requests = inputs.dependencies.map((dependency) => localDependency(dependency, packages));
  for (const request of requests.filter((found) => found !== undefined)) {
    pending.push(request);
  }
  return !requests.includes(undefined);
}

function resolve(
  name: string,
  packages: ReadonlyMap<string, CargoPackage>,
): Map<string, Set<string>> | undefined {
  const pending: Request[] = [{ name, defaults: true, features: [] }];
  const found = new Map<string, Set<string>>();
  for (const request of pending) {
    const inputs = supported(packages.get(request.name));
    if (inputs === undefined) {
      return undefined;
    }
    const known = found.get(request.name);
    const active = known ?? new Set<string>();
    found.set(request.name, active);
    if (known === undefined && !addDependencies(inputs, packages, pending)) {
      return undefined;
    }
    if (!enable(request, inputs.features, active)) {
      return undefined;
    }
  }
  return found;
}

export function localFeatures(
  workspace: CargoWorkspace,
  names: readonly string[],
): { readonly alone: readonly Alone[]; readonly together: Features } | undefined {
  const packages = new Map(workspace.packages.map((member) => [member.name, member]));
  const together = new Map<string, Set<string>>();
  const alone: Alone[] = [];
  for (const name of names) {
    const features = resolve(name, packages);
    if (features === undefined) {
      return undefined;
    }
    for (const [crate, active] of features) {
      together.set(crate, new Set([...(together.get(crate) ?? []), ...active]));
    }
    alone.push({ name, features: sortedFeatures(features) });
  }
  return { alone, together: sortedFeatures(together) };
}

export function localPathsMatch(workspace: CargoWorkspace, output: string): boolean {
  const paths = new Map(
    workspace.packages.map(({ name, manifestPath }) => [name, path.dirname(manifestPath)]),
  );
  return output.split(/\r?\n/u).every((line) => {
    if (line === '') {
      return true;
    }
    const [, name = '', folder] = /^\d+([^\d\s]\S*) v\S+ \((.*)\)\t/u.exec(line) ?? [];
    return folder !== undefined && paths.get(name) === folder;
  });
}
