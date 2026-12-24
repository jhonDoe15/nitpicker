type Environment = Readonly<Record<string, string | undefined>>;

export function engineSettingOf({ NITPICKER_ENGINE: setting = '' }: Environment): string {
  return setting;
}

export function withEngineSetting(environment: Environment, setting: unknown): Environment {
  return typeof setting === 'string' ? { ...environment, NITPICKER_ENGINE: setting } : environment;
}
