const PROXY_VARIABLES = ['HTTPS_PROXY', 'https_proxy', 'HTTP_PROXY', 'http_proxy'];

type Environment = Readonly<Record<string, string | undefined>>;

/** The environment of the cache request: Node's `fetch` reads the proxy variables only when told to. */
export function workerEnvironment(
  authHeader: string | undefined,
  environment: Environment = process.env,
): Environment {
  const proxied = PROXY_VARIABLES.some((name) => (environment[name] ?? '') !== '');
  return {
    ...environment,
    ...(proxied ? { NODE_USE_ENV_PROXY: '1' } : {}),
    NITPICKER_CACHE_AUTH_HEADER_VALUE: authHeader ?? '',
  };
}

export function warnUnreachable(baseUrl: string): void {
  const host = URL.parse(baseUrl)?.host ?? 'the configured address';
  process.emitWarning(
    `the remote findings cache at ${host} could not be used, so this run goes on without it`,
  );
}
