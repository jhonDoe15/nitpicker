class AppError extends Error {}
class DeepError extends AppError {}
declare function load(): Promise<number>;
declare function maybe(): Promise<string> | undefined;
declare function either(): string | number;
declare const text: "a" | "b";

export async function run<T extends AppError>(given: T) {
  const pending = load();
  const later = maybe();
  const mixed = either();
  const failure = new DeepError();
  const plain = new Error();
  const word = text;
  const passed = given;
  return [pending, later, mixed, failure, plain, word, passed];
}
