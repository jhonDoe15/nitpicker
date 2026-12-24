import { existsSync, mkdirSync, readdirSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { ESLINT_REGISTRY_PART_FOLDERS } from '../eslint-registry.mjs';

export function replaceFile(temporary, target, rename = renameSync) {
  try {
    rename(temporary, target);
  } catch (error) {
    rmSync(temporary, { force: true });
    if (error.code !== 'EPERM' || !existsSync(target)) {
      throw error;
    }
  }
}

export function removeStaleParts(root, generated) {
  for (const parts of ESLINT_REGISTRY_PART_FOLDERS) {
    const folder = path.resolve(root, parts);
    mkdirSync(folder, { recursive: true });
    for (const name of readdirSync(folder).filter((each) => !generated.has(`${parts}/${each}`))) {
      rmSync(insideRoot(folder, name, name));
    }
  }
}

function insideRoot(root, file, name) {
  const full = path.resolve(root, name);
  if (!full.startsWith(root + path.sep)) {
    throw new Error(`The generated file ${file} is outside the repository`);
  }
  return full;
}

export function writeGenerated(root, generated) {
  for (const [file, text] of generated) {
    const target = insideRoot(root, file, file);
    mkdirSync(path.dirname(target), { recursive: true });
    const temporary = insideRoot(root, file, `${file}.${String(process.pid)}.tmp`);
    writeFileSync(temporary, text);
    replaceFile(temporary, target);
  }
}
