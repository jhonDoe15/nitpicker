declare const flag: boolean;

export function fail(): never {
  return process.exit(1);
}

if (import.meta.main) {
  process.exit(0);
}

if (flag) {
  process.exit(2);
}

if (require.main === module) {
  process.exit(0);
} else {
  process.exit(3);
}

if (import.meta.main) {
  console.log('main');
} else {
  process.exit(4);
}

export const guarded = import.meta.main ? process.exit(5) : 0;
