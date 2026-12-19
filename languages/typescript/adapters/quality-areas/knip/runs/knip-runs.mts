import { existsSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { inspect } from 'node:util';
import { KNIP_REPORT_FILE_VARIABLE } from '../knip-reporter.mts';

type KnipRun = { readonly config: string; readonly report: string };

type Request = { readonly cli: string; readonly reporter: string; readonly runs: KnipRun[] };

function requestOf([cli = '', reporter = '', ...files]: readonly string[]): Request {
  const runs = Array.from({ length: Math.floor(files.length / 2) }, (_, index) => ({
    config: files[index * 2] ?? '',
    report: files[index * 2 + 1] ?? '',
  }));
  return { cli, reporter, runs };
}

type Imported =
  { readonly kind: 'imported' } | { readonly kind: 'failed'; readonly error: unknown };

async function importedCli(cli: string, index: number): Promise<Imported> {
  try {
    await import(`${pathToFileURL(cli).href}?run=${String(index)}`);
    return { kind: 'imported' };
  } catch (error) {
    return { kind: 'failed', error };
  }
}

async function ranKnip({ cli, reporter }: Request, run: KnipRun, index: number): Promise<boolean> {
  process.argv.splice(1, Number.POSITIVE_INFINITY, cli, '--config', run.config, '--reporter', reporter);
  process.env[KNIP_REPORT_FILE_VARIABLE] = run.report;
  process.exitCode = undefined;
  const outcome = await importedCli(cli, index);
  if (outcome.kind === 'failed') {
    process.stderr.write(`${inspect(outcome.error)}\n`);
    return false;
  }
  return existsSync(run.report);
}

async function runAll(request: Request): Promise<void> {
  for (const [index, run] of request.runs.entries()) {
    if (!(await ranKnip(request, run, index))) {
      return;
    }
  }
}

await runAll(requestOf(process.argv.slice(2)));
process.exitCode = 0;
