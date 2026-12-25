export async function upload(files: Record<string, string>) {
  await Promise.all(Object.keys(files).map((name) => fetch(files[name])));
}
