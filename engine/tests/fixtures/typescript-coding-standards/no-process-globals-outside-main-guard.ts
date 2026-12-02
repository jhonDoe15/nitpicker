export function run(args: string[]): number {
  return args.length;
}

process.exit(1);
process.exitCode = 1;
const args = process?.argv;
(process).exit(2);
process['exit'](3);
const mode = process.env.MODE;

if (import.meta.main) {
  process.exit(run(process.argv));
}

if (require.main === module) {
  process.exitCode = 0;
} else {
  process.exit();
}

if (import.meta.main) {
  const later = () => process.argv;
  later();
}

if (process.argv.length > 2 && import.meta.main) {
  run([]);
}

if (mode === 'x') {
  process.exit(4);
}
