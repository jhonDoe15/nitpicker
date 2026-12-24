import { ENGINE_OVERRIDE } from '../engine-binary.mts';

type Environment = Readonly<Record<string, string | undefined>>;

export function engineSettingOf(environment: Environment): string {
  return environment[ENGINE_OVERRIDE] ?? '';
}

export function withEngineSetting(environment: Environment, setting: unknown): Environment {
  return typeof setting === 'string' ? { ...environment, [ENGINE_OVERRIDE]: setting } : environment;
}
