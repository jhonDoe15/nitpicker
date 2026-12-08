export default function handleRequest() {
  return new Promise((resolve, reject) => {
    setTimeout(() => abort(), 6000);
    const { pipe, abort } = render({
      onShellReady() { resolve(new Response()); },
      onShellError(e: unknown) { reject(e); },
    });
  });
}