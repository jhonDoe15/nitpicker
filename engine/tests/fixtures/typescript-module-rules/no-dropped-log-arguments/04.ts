import bunyan from 'bunyan';
const log = bunyan.createLogger({ name: 'app' });
const winston = require('winston');
const logger = winston.createLogger({ level: process.env.LEVEL || 'info' });
logger.info('loaded %s', 'x');