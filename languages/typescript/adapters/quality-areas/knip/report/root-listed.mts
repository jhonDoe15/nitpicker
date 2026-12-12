import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fieldOf, fieldsOf } from '../../../../../../shared/values/readers.mts';
import { PACKAGE_RULE_IDS } from '../../../../../../shared/project-rules/hygiene-rules.mts';

const TOOL_CONFIG = /^[\w-]+\.config\.[cm]?[jt]s$|^\.[\w-]+rc(?:\.[cm]?[jt]s)?$/u;
const UNLISTED = PACKAGE_RULE_IDS.unlistedDependency;
const SECTIONS = ['dependencies', 'devDependencies', 'optionalDependencies', 'peerDependencies'];

function listedNames(directory: string): string[] {
  const file = path.join(directory, 'package.json');
  if (!existsSync(file)) {
    return [];
  }
  try {
    const manifest: unknown = JSON.parse(readFileSync(file, 'utf8'));
    return SECTIONS.flatMap((section) => Object.keys(fieldsOf(fieldOf(manifest, section))));
  } catch {
    return [];
  }
}

function isWorkspaceRoot(directory: string): boolean {
  if (existsSync(path.join(directory, 'pnpm-workspace.yaml'))) {
    return true;
  }
  try {
    const manifest: unknown = JSON.parse(
      readFileSync(path.join(directory, 'package.json'), 'utf8'),
    );
    return fieldOf(manifest, 'workspaces') !== undefined;
  } catch {
    return false;
  }
}

function ancestorListed(projectRoot: string): Set<string> {
  const visited: string[] = [];
  let directory = path.resolve(projectRoot);
  while (!existsSync(path.join(directory, '.git'))) {
    const parent = path.dirname(directory);
    if (parent === directory) {
      return new Set();
    }
    directory = parent;
    visited.push(directory);
    if (isWorkspaceRoot(directory)) {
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
