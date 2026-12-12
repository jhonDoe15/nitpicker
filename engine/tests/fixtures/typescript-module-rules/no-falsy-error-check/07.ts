import bunyan from 'bunyan';
const log = bunyan.createLogger({ name: 'app' });
try { run(); } catch (e) { const failed = !!e; return failed; }