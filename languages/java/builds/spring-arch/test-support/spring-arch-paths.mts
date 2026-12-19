import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { SPRING_ARCH_ENGINE_LOG } from '../spring-arch-engine.mts';

type Environment = Readonly<Record<string, string | undefined>>;

export function springArchEngineMissing(environment: Environment): boolean {
  return findEngine(environment) === undefined;
}

export function springArchRanOnEngine(reportDirectory: string): boolean {
  const log = path.join(reportDirectory, SPRING_ARCH_ENGINE_LOG);
  return existsSync(log) && readFileSync(log, 'utf8').startsWith('the engine ran');
}
