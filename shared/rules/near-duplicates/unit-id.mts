const JVM_FILE = /\.(?:java|kts?)$/u;

export function unitIdOf({ file, name }: { readonly file: string; readonly name: string }): string {
  return `${file}#${name}`;
}

export function isJvmFile({ file }: { readonly file: string }): boolean {
  return JVM_FILE.test(file);
}
