function waitForCode(server: Server) {
  return new Promise<string>((resolve, reject) => {
    const t = setTimeout(() => reject(new Error('timeout')), 5000); server.on('close', () => clearTimeout(t));
    server.on('request', (req) => { resolve(req.code); });
  });
}