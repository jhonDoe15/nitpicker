import { readFileSync } from 'node:fs';
import path from 'node:path';
import { isFile } from '../../../shared/filesystem.mts';
import { parseWithModule } from '../../../shared/values/parse-module.mts';
import { fieldOf, isPlainObject } from '../../../shared/values/readers.mts';

type TomlDocument = { readonly value: unknown; readonly unreadable?: true };

export function parseToml(text: string): unknown {
  return parseWithModule('smol-toml', text);
}

export function parsedToml(text: string): TomlDocument {
  try {
    return { value: parseToml(text) };
  } catch {
    return { value: undefined, unreadable: true };
  }
}

export function readToml(file: string): unknown {
  return isFile(file) ? parsedToml(readFileSync(file, 'utf8')).value : undefined;
}

function workspaceIn(pyproject: unknown): Record<string, unknown> | undefined {
  const workspace = fieldOf(fieldOf(fieldOf(pyproject, 'tool'), 'uv'), 'workspace');
  return isPlainObject(workspace) ? workspace : undefined;
}

export function readPyproject(directory: string): unknown {
  return readToml(path.join(directory, 'pyproject.toml'));
}

export function uvWorkspaceOf(directory: string): Record<string, unknown> | undefined {
  return workspaceIn(readPyproject(directory));
}

export function declaresUvWorkspace(text: string): boolean {
  return workspaceIn(parsedToml(text).value) !== undefined;
}
