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
const COMMENT_LINE = /^\s*(?:\/\/|\/?\*).*$/gmu;

function gradleScripts(projectRoot: string): string[] {
  return projectFilesUnder(projectRoot)
    .filter((file) => GRADLE_SCRIPT.test(file))
    .map((file) => readFileSync(file, 'utf8').replaceAll(COMMENT_LINE, ''));
}

function quotes(script: string, name: string): boolean {
  return new RegExp(String.raw`(["'])(?:[^"'\n]*/)?${escapeRegExp(name)}\1`, 'u').test(script);
}

export function calledFromGradle(projectRoot: string): (finding: ExportFinding) => boolean {
  let scripts: readonly string[] | undefined;
  return ({ rule, path: file, symbol }) => {
    if (!EXPORT_RULES.has(rule) || symbol === undefined) {
      return false;
    }
    scripts ??= gradleScripts(projectRoot);
    return scripts.some(
      (script) => quotes(script, path.posix.basename(file)) && quotes(script, symbol),
    );
  };
}
