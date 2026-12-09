import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { SPRING_ARCH_ENGINE_LOG } from '../spring-arch-engine.mts';

type Environment = Readonly<Record<string, string | undefined>>;

export type SpringArchPath = {
  readonly name: 'ArchUnit' | 'engine';
  readonly environment: Environment;
};

export function archUnitPath(environment: Environment = process.env): SpringArchPath {
  return { name: 'ArchUnit', environment: { ...environment, NITPICKER_ENGINE: 'off' } };
}

export function springArchPaths(environment: Environment = process.env): SpringArchPath[] {
  const archUnit = archUnitPath(environment);
  return findEngine(environment) === undefined
    ? [archUnit]
    : [archUnit, { name: 'engine', environment }];
}

export function springArchRanOn(reportDirectory: string): SpringArchPath['name'] {
  const log = path.join(reportDirectory, SPRING_ARCH_ENGINE_LOG);
  return existsSync(log) && readFileSync(log, 'utf8').startsWith('the engine ran')
    ? 'engine'
    : 'ArchUnit';
}
