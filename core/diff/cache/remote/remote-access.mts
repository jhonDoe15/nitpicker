export function warnUnreachable(baseUrl: string): void {
  const host = URL.parse(baseUrl)?.host ?? 'the configured address';
  process.emitWarning(
    `the remote findings cache at ${host} could not be used, so this run goes on without it`,
  );
}
