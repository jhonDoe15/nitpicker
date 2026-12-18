import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fieldOf, fieldsOf } from '../../../../../../shared/values/readers.mts';
import { PACKAGE_RULE_IDS } from '../../../../../../shared/project-rules/hygiene-rules.mts';

const TOOL_CONFIG = /^[\w-]+\.config\.[cm]?[jt]s$|^\.[\w-]+rc(?:\.[cm]?[jt]s)?$/u;
const UNLISTED = PACKAGE_RULE_IDS.unlistedDependency;
const SECTIONS = ['dependencies', 'devDependencies', 'optionalDependencies', 'peerDependencies'];

type Manifest = { readonly manifest: unknown } | { readonly unreadable: unknown };

function manifestOf(directory: string): Manifest {
  try {
    return { manifest: JSON.parse(readFileSync(path.join(directory, 'package.json'), 'utf8')) };
  } catch (error) {
    return { unreadable: error };
  }
}

function listedNames(directory: string): string[] {
  const read = manifestOf(directory);
  if ('unreadable' in read) {
    return [];
  }
  return SECTIONS.flatMap((section) => Object.keys(fieldsOf(fieldOf(read.manifest, section))));
}

function isWorkspaceRoot(directory: string): boolean {
  if (existsSync(path.join(directory, 'pnpm-workspace.yaml'))) {
    return true;
  }
  const read = manifestOf(directory);
  return !('unreadable' in read) && fieldOf(read.manifest, 'workspaces') !== undefined;
}

function ancestorListed(projectRoot: string): Set<string> {
  const visited: string[] = [];
  const chain = [path.resolve(projectRoot)];
  for (const directory of chain) {
    const parent = path.dirname(directory);
    if (existsSync(path.join(directory, '.git')) || parent === directory) {
      return new Set();
    }
    chain.push(parent);
    visited.push(parent);
    if (isWorkspaceRoot(parent)) {
      return new Set(visited.flatMap(listedNames));
    }
  }
  return new Set();
}

export function rootListedConfigDependency(
  projectRoot: string,
): (finding: {
  readonly rule: string;
  readonly path: string;
  readonly symbol?: string;
}) => boolean {
  let listed: Set<string> | undefined;
  return ({ rule, path: file, symbol }) => {
    if (rule !== UNLISTED || symbol === undefined || !TOOL_CONFIG.test(path.posix.basename(file))) {
      return false;
    }
    listed ??= ancestorListed(projectRoot);
    return listed.has(symbol);
  };
}
