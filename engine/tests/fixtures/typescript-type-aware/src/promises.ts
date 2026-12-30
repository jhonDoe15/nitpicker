declare function load(): Promise<number>;
load();
export async function count(items: number[]): Promise<number> {
  await items;
  return items.length + (await load());
}
enum Left {
  One,
}
enum Right {
  Two,
}
declare const left: Left;
declare const right: Right;
export const same = left === (right as unknown as Left);
export const text = `${{}}`;
