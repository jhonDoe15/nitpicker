import { existsSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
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

async function ranKnip({ cli, reporter }: Request, run: KnipRun, index: number): Promise<boolean> {
  process.argv = [process.execPath, cli, '--config', run.config, '--reporter', reporter];
  process.env[KNIP_REPORT_FILE_VARIABLE] = run.report;
  process.exitCode = undefined;
  try {
    await import(`${pathToFileURL(cli).href}?run=${String(index)}`);
  } catch (error) {
    console.error(error);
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
