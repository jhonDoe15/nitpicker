import {
  answeredByEngine,
  type EngineAnnotationOptions,
} from '../../jar-annotations/engine/engine-annotations.mts';

export type DependencyUsage = ReadonlyMap<string, readonly boolean[]>;

export function usageFromEngine(
  reports: readonly string[],
  hooks?: EngineAnnotationOptions,
): DependencyUsage {
  const request = { command: 'java-class-usage', flag: '--reports', items: reports };
  const answered = answeredByEngine({ ...request, unread: 'the class usage' }, hooks);
  const lists = [...answered].flatMap(([report, flags]) =>
    Array.isArray(flags) ? [[report, flags.map((flag) => flag === true)] as const] : [],
  );
  return new Map(lists);
}
