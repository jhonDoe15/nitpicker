function waitForCode(server: Server) {
  return new Promise<string>((resolve, reject) => {
    globalThis.setTimeout(() => server.destroy(), 5000);
    server.on('request', (req) => { resolve(req.code); });
  });
}