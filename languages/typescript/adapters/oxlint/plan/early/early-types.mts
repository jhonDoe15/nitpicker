const TYPESCRIPT_FILE = /\.[cm]?tsx?$/u;

export function isTypeScriptFile(name: string): boolean {
  return TYPESCRIPT_FILE.test(name);
}
