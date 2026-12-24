export function attempt<T>(run: () => T) {
  try {
    return run();
  } catch {
    return undefined;
  }
}

export function valueOr<T>(run: () => T) {
  return attempt(run);
}

export function run<T>(body: () => T) {
  return body();
}

export function after(source: string, text: string) {
  return source + text;
}
