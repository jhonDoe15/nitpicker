function waitForCode(server: Server) {
  return new Promise<string>((resolve, reject) => {
    setTimeout(() => reject(new Error('timeout')), 5000).unref();
    server.on('request', (req) => { resolve(req.code); });
  });
}