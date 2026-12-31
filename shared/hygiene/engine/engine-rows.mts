import { mkdtempSync, rmSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../processes/run-folder/run-folder.mts';
import { runEngineSync, writtenFile } from '../../engine/engine-run.mts';
import { noteMissingEngine } from '../../engine/notices/notice-scope.mts';
import { TOOL_RUN_CEILING_MS } from '../../processes/deadlines.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../values/readers.mts';
import { exceptionHint } from '../rules.mts';
import type { Finding } from '../../values/findings.mts';

type ListFile = (name: string, files: readonly string[] | undefined) => string;

export type EngineRequest = {
  readonly tool: string;
  readonly binary: string | undefined;
  readonly unchecked: string;
  readonly rules: ReadonlySet<string>;
  readonly classification?: 'enforceable' | 'descriptive';
  readonly commandArguments: (list: ListFile) => readonly string[];
};

type EngineCall = Pick<EngineRequest, 'commandArguments'> & { readonly binary: string };

function engineRows({ binary, commandArguments }: EngineCall): readonly unknown[] {
  const scratch = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-hygiene-'));
  try {
    function list(name: string, files: readonly string[] = []): string {
      return writtenFile(path.join(scratch, name), `${files.join('\n')}\n`);
    }
    const given = commandArguments(list);
    const run = runEngineSync(given, { binary, timeoutMs: TOOL_RUN_CEILING_MS });
    if (run.status !== 0) {
      throw new Error(`nitpicker-engine ${textOf(given[0])} failed: ${run.stderr.trim()}`);
    }
    return listOf(fieldOf(parseJson(run.stdout), 'findings'));
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

export function engineHygieneFindings(request: EngineRequest): Finding[] {
  const { binary, commandArguments, rules, unchecked, tool } = request;
  if (binary === undefined) {
    noteMissingEngine({
      step: `hygiene-${[...rules].join('-')}`,
      tool,
      label: 'another tool',
      unchecked,
    });
    return [];
  }
  const seen = new Map<string, number>();
  return engineRows({ binary, commandArguments })
    .filter((row) => rules.has(textOf(fieldOf(row, 'rule'))))
    .map((row) => {
      const rule = textOf(fieldOf(row, 'rule'));
      const file = textOf(fieldOf(row, 'file'));
      const message = textOf(fieldOf(row, 'message'));
      const key = JSON.stringify([rule, file, message]);
      const count = (seen.get(key) ?? 0) + 1;
      seen.set(key, count);
      const identity = `${rule}|${file}|${message}`;
      return {
        tool,
        rule,
        path: file,
        identity: count === 1 ? identity : `${identity}|#${String(count)}`,
        message: `${message} ${exceptionHint(rule, file)}`,
        classification: request.classification ?? 'enforceable',
        location: { line: Number(fieldOf(row, 'line')) },
      };
    });
}
