import { readFileSync } from 'node:fs';
import path from 'node:path';
import { escapeRegExp } from '../../../../../../shared/paths/glob.mts';
import { projectFilesUnder } from '../../../../../../shared/project-files/project-files.mts';

type ExportFinding = {
  readonly rule: string;
  readonly path: string;
  readonly symbol?: string | undefined;
};

const EXPORT_RULES = new Set(['exports', 'test-only-export']);
const GRADLE_SCRIPT = /\.gradle(?:\.kts)?$/u;
const COMMENTS = /^\s*(?:\/\/.*$|\/\*[\s\S]*?\*\/)/gmu;

function gradleScripts(projectRoot: string): string[] {
  return projectFilesUnder(projectRoot)
    .filter((file) => GRADLE_SCRIPT.test(file))
    .map((file) => readFileSync(file, 'utf8').replaceAll(COMMENTS, ''));
}

function namesFile(script: string, file: string): boolean {
  const folder = path.posix.basename(path.posix.dirname(file));
  const name = escapeRegExp(path.posix.basename(file));
  const inFolder = folder === '' || folder === '.' || script.includes(`${folder}/`);
  return inFolder && new RegExp(String.raw`(["'])(?:[^"'\n]*/)?${name}\1`, 'u').test(script);
}

function passesName(script: string, name: string): boolean {
  return new RegExp(String.raw`,\s*(["'])${escapeRegExp(name)}\1`, 'u').test(script);
}

export function calledFromGradle(projectRoot: string): (finding: ExportFinding) => boolean {
  let scripts: readonly string[] | undefined;
  return ({ rule, path: file, symbol }) => {
    if (!EXPORT_RULES.has(rule) || symbol === undefined) {
      return false;
    }
    scripts ??= gradleScripts(projectRoot);
    return scripts.some((script) => namesFile(script, file) && passesName(script, symbol));
  };
}
