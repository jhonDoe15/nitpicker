function waitForCode(server: Server) {
  return new Promise<string>((resolve, reject) => {
    setTimeout(() => { log(1); }, 5000);
    server.on('request', (req) => { resolve(req.code); });
  });
}