declare function fallback(): number;

export function plain(limit?: number) {
  return limit || 10;
}

export function wrapped(limit?: number) {
  return (limit) /* first */ || 10;
}

export function chained(limit?: number, other?: number) {
  return limit || other || 10;
}

export function nested(limit?: number) {
  return (limit || 10) ?? 3;
}

export function ternary(limit?: number) {
  return limit ? limit : fallback();
}

export function commented(limit?: number) {
  return limit ? /* kept */ limit : 10;
}

export function computed(limit?: number) {
  return limit ? limit : 10 + 1;
}

type Options = { name?: string; flag?: boolean };

export function member(options: Options) {
  return options.name || 'none';
}

export function optional(options?: Options) {
  return options?.name ? options?.name : `none`;
}

export function flag(options: Options) {
  return options.flag || undefined;
}

export function spaced(limit?: number) {
  return limit​|| 10;
}
