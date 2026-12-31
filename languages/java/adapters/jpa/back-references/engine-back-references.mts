import {
  answeredByEngine,
  type EngineAnnotationOptions,
} from '../../../builds/jar-annotations/engine/engine-annotations.mts';

export type Asked = { readonly file: string; readonly line: number };

export function droppedByEngine(
  sources: readonly string[],
  asked: readonly Asked[],
  hooks?: EngineAnnotationOptions,
): ReadonlySet<number> | undefined {
  const items = [
    ...sources.map((file) => `source\t${file}`),
    ...asked.map(({ file, line }) => `finding\t${String(line)}\t${file}`),
  ];
  const request = { command: 'java-back-references', flag: '--request', items };
  const dropped = answeredByEngine({ ...request, unread: 'the back references' }, hooks).get(
    'dropped',
  );
  return Array.isArray(dropped) ? new Set(dropped.map(Number)) : undefined;
}
