import { connect } from 'node:net';
import path from 'node:path';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import {
  QUEUED_CALL_LIMIT_MS,
  sharedTypedServer,
} from '../../../../../shared/engine/typed-server/typed-server.mts';
import { fieldOf, parseJson } from '../../../../../shared/values/readers.mts';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import {
  nativeCompilerPath,
  type TypeScriptCompiler,
} from '../../typed-engine/compiler-binary.mts';
import {
  type Collected,
  type NativeDiagnostic,
  type ProgramFiles,
  withoutConfigLocation,
  withoutRootConfigLocation,
} from '../native-api.mts';
import { type AmbientRequest, withAmbientRequest } from './ambient-request.mts';

export const TYPECHECK_COMMAND = 'typescript-typecheck';

export type ServedRequest = {
  readonly configPath: string;
  readonly scopedConfigPath: string | undefined;
  readonly compiler: TypeScriptCompiler;
  readonly environment: Environment;
  readonly reportedRoot?: string | undefined;
  readonly limitMs?: number;
};

function isNativeDiagnostic(value: unknown): value is NativeDiagnostic {
  return (
    typeof fieldOf(value, 'code') === 'number' &&
    typeof fieldOf(value, 'pos') === 'number' &&
    typeof fieldOf(value, 'end') === 'number' &&
    typeof fieldOf(value, 'text') === 'string'
  );
}

function diagnosticsOf(value: unknown): readonly NativeDiagnostic[] | undefined {
  return Array.isArray(value) && value.every(isNativeDiagnostic) ? value : undefined;
}

function filesOf(value: unknown): ProgramFiles | undefined | false {
  if (value === null || value === undefined) {
    return undefined;
  }
  const complete = fieldOf(value, 'complete');
  const scoped = fieldOf(value, 'scoped');
  return isTextList(complete) && isTextList(scoped) ? { complete, scoped } : false;
}

function isTextList(value: unknown): value is readonly string[] {
  return Array.isArray(value) && value.every((item) => typeof item === 'string');
}

export function collectedFrom(answer: unknown, configPath: string): Collected | undefined {
  if (fieldOf(answer, 'status') !== 0) {
    return undefined;
  }
  const result = fieldOf(answer, 'findings');
  const configErrors = diagnosticsOf(fieldOf(result, 'configErrors'));
  const program = diagnosticsOf(fieldOf(result, 'program'));
  const checked = diagnosticsOf(fieldOf(result, 'diagnostics'));
  const rootFiles = fieldOf(result, 'rootFiles');
  if (configErrors === undefined || program === undefined || checked === undefined) {
    return undefined;
  }
  const files = filesOf(fieldOf(result, 'files'));
  if (typeof rootFiles !== 'number' || files === false) {
    return undefined;
  }
  return {
    hasRootFiles: rootFiles > 0,
    configErrors: configErrors.map((diagnostic) =>
      withoutRootConfigLocation(diagnostic, configPath),
    ),
    diagnostics: [...program.map(withoutConfigLocation), ...checked],
    files,
  };
}

function firstAnswerLine(
  address: string,
  line: string,
  limitMs: number,
): Promise<string | undefined> {
  return new Promise((resolve, reject) => {
    let received = '';
    const socket = connect(address);
    const timer = setTimeout(() => {
      socket.destroy();
    }, limitMs);
    timer.unref();
    socket.setEncoding('utf8');
    socket.on('error', (error) => {
      clearTimeout(timer);
      reject(error);
    });
    socket.on('data', (chunk: string) => {
      received += chunk;
    });
    socket.on('close', () => {
      clearTimeout(timer);
      const end = received.indexOf('\n');
      resolve(end < 0 ? undefined : received.slice(0, end));
    });
    socket.write(`${line}\n`);
  });
}

function jobLine(
  compiler: string,
  request: ServedRequest,
  ambient: AmbientRequest | undefined,
): string {
  const { configPath, scopedConfigPath, reportedRoot } = request;
  const scoped = scopedConfigPath === undefined ? [] : ['--scoped', path.resolve(scopedConfigPath)];
  const reported = reportedRoot === undefined ? [] : ['--reported', path.resolve(reportedRoot)];
  const args = [
    '--compiler',
    compiler,
    '--project',
    path.resolve(configPath),
    ...scoped,
    ...reported,
    ...(ambient === undefined ? [] : ['--ambient', JSON.stringify(ambient)]),
  ];
  return JSON.stringify({ command: TYPECHECK_COMMAND, args });
}

/**
 * The type check's diagnostics from the run's shared compiler server, as a compiler of the check's own would
 * collect them. Undefined when the run has no shared server, the connection fails or it gives no answer: the check
 * then opens its own.
 */
export async function servedCollected(request: ServedRequest): Promise<Collected | undefined> {
  const { environment } = request;
  const address = sharedTypedServer(environment);
  const compiler = nativeCompilerPath({ compiler: request.compiler, environment });
  if (address === undefined || compiler === undefined) {
    return undefined;
  }
  const answer = await withAmbientRequest(request, async (ambient) => {
    const line = jobLine(compiler, request, ambient);
    const [exchange] = await Promise.allSettled([
      firstAnswerLine(address, line, request.limitMs ?? QUEUED_CALL_LIMIT_MS),
    ]);
    return exchange.status === 'fulfilled' ? exchange.value : undefined;
  });
  return answer === undefined
    ? undefined
    : collectedFrom(
        valueOr(() => parseJson(answer), undefined),
        request.configPath,
      );
}
