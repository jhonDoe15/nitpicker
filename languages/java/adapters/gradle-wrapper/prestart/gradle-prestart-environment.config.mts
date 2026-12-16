export function prestartEnvironment(
  variables: NodeJS.ProcessEnv = process.env,
): Readonly<Record<string, string | undefined>> {
  return variables;
}
