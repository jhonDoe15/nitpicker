function waitForCode(server: Server) {
  return new Promise<string>((resolve, reject) => {
    setTimeout(() => { server.close(); reject(new Error('OAuth callback timeout')); }, 300000);
    server.on('request', (req) => { resolve(req.code); });
  });
}