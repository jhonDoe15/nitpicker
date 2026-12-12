import bunyan from 'bunyan';
const log = bunyan.createLogger({ name: 'app' });
log.info({ id }, `loaded order ${id}`);