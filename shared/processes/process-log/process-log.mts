import { appendFileSync, mkdirSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../paths/checkout-module.mts';

export const PROCESS_LOG_VARIABLE = 'NITPICKER_PROCESS_LOG';
export const PROCESS_PACKAGE_VARIABLE = 'NITPICKER_PROCESS_PACKAGE';

const PACKAGE_ROOT = fileURLToPath(new URL('../../..', import.meta.url));
const PRELOAD_MODULE = new URL('./process-log-preload.mjs', import.meta.url);
const MICROSECONDS_PER_MS = 1000;
const KILOBYTES_PER_MB = 1024;

export type ProcessLogLine = {
  readonly script: string;
  readonly pid: number;
  readonly parent: number;
  readonly packages: readonly string[];
  readonly tasks: number;
  readonly wallMs: number;
  readonly userCpuMs: number;
  readonly systemCpuMs: number;
  readonly peakRssMb: number;
};

export type LogHost = Pick<
  NodeJS.Process,
  'argv' | 'cwd' | 'env' | 'once' | 'pid' | 'ppid' | 'resourceUsage'
>;

const served = { tasks: 0, packages: new Set<string>(), started: false };

export function scriptName(entry: string | undefined, packageRoot = PACKAGE_ROOT): string {
  if (entry === undefined || entry === '') {
    return 'eval';
  }
  const relative = path.relative(packageRoot, path.resolve(entry));
  return relative.startsWith('..') || path.isAbsolute(relative)
    ? entry
    : relative.split(path.sep).join('/');
}

export function withPreload(nodeOptions: string | undefined): string {
  const preloadOption = `--import=${checkoutModuleUrl(PRELOAD_MODULE).href}`;
  const options = nodeOptions?.trim() ?? '';
  if (options.split(/\s+/u).includes(preloadOption)) {
    return options;
  }
  return options === '' ? preloadOption : `${options} ${preloadOption}`;
}

type Environment = Readonly<Record<string, string | undefined>>;

function logged(environment: Environment): boolean {
  return (environment[PROCESS_LOG_VARIABLE] ?? '') !== '';
}

export function withProcessPackage<Env extends Environment>(environment: Env, label: string): Env {
  return logged(environment) ? { ...environment, [PROCESS_PACKAGE_VARIABLE]: label } : environment;
}

export function enterProcessTask(
  environment: Environment,
  folder: string,
  host: Pick<NodeJS.Process, 'env'> = process,
): void {
  const label = environment[PROCESS_PACKAGE_VARIABLE];
  served.tasks += 1;
  served.packages.add(label ?? folder);
  if (label === undefined) {
    Reflect.deleteProperty(host.env, PROCESS_PACKAGE_VARIABLE);
  } else {
    host.env[PROCESS_PACKAGE_VARIABLE] = label;
  }
}

export function processLogLine(host: LogHost, wallMs: number): ProcessLogLine {
  const usage = host.resourceUsage();
  return {
    script: scriptName(host.argv[1]),
    pid: host.pid,
    parent: host.ppid,
    packages:
      served.packages.size === 0
        ? [host.env[PROCESS_PACKAGE_VARIABLE] ?? host.cwd()]
        : [...served.packages],
    tasks: served.tasks,
    wallMs: Math.round(wallMs),
    userCpuMs: Math.round(usage.userCPUTime / MICROSECONDS_PER_MS),
    systemCpuMs: Math.round(usage.systemCPUTime / MICROSECONDS_PER_MS),
    peakRssMb: Math.round(usage.maxRSS / KILOBYTES_PER_MB),
  };
}

export function startProcessLog(host: LogHost = process): void {
  const file = host.env[PROCESS_LOG_VARIABLE];
  if (file === undefined || file === '' || served.started) {
    return;
  }
  served.started = true;
  host.once('exit', () => {
    appendFileSync(file, `${JSON.stringify(processLogLine(host, performance.now()))}\n`);
  });
}

export function enableProcessLog(host: LogHost = process): void {
  const file = host.env[PROCESS_LOG_VARIABLE];
  if (file === undefined || file === '') {
    return;
  }
  const absolute = path.resolve(file);
  mkdirSync(path.dirname(absolute), { recursive: true });
  host.env[PROCESS_LOG_VARIABLE] = absolute;
  host.env['NODE_OPTIONS'] = withPreload(host.env['NODE_OPTIONS']);
  startProcessLog(host);
}
