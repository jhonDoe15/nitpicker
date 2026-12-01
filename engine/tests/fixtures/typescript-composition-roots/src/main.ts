// A composition root: branches are reported, process access is not.
const mode = process.env.MODE;
declare const flag: boolean;
declare const config: { port?: number; name?: string } | undefined;
declare function wire(value: unknown): void;
declare const items: string[];

if (flag) {
  wire(1);
} else {
  wire(2);
}
wire(flag ? 1 : 2);
switch (mode) {
  case 'a':
    wire('a');
    break;
  default:
    wire('b');
}
wire(config?.port);
for (let i = 0; i < 3; i++) {
  wire(i);
}
for (const key in items) {
  wire(key);
}
for (const item of items) {
  wire(item);
}
while (flag) {
  wire(0);
}
do {
  wire(0);
} while (flag);
wire(config?.name ?? 'x');
wire(mode || 'dev');
wire(mode || `dev`);
wire(mode || {});
wire(mode || []);
wire(mode || String(1));
wire(mode || new Date());
wire(mode || flag);
wire(mode && flag);
if (import.meta.main) {
  wire(flag ? 1 : 2);
  process.exit(0);
}
if (require.main === module) {
  wire(0);
} else {
  wire(flag ? 3 : 4);
}
if (flag) throw new Error('flag');
if (flag) {
  throw new Error('flag');
}
if (flag) {
  throw new Error('flag');
} else {
  wire(1);
}
if (flag) {
  wire(1);
  throw new Error('flag');
}
