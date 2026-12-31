import { realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { runHygieneCli } from '../../../shared/hygiene/runner.mts';
import { yamlDocuments } from '../../tooling/yaml/yaml-documents.mts';
import type { Environment } from '../../../shared/processes/environment.mts';

type Output = { write(text: string): unknown };

export function hostedRun(
  args: readonly string[],
  { stdout, stderr }: { readonly stdout: Output; readonly stderr: Output },
  environment: Environment,
): number {
  return runHygieneCli({
    commandArguments: args,
    stdout,
    stderr,
    environment,
    parseYaml: yamlDocuments,
  });
}

const [, invoked] = process.argv;
if (invoked !== undefined && realpathSync(invoked) === fileURLToPath(import.meta.url)) {
  process.exitCode = hostedRun(process.argv.slice(2), process, process.env);
}
