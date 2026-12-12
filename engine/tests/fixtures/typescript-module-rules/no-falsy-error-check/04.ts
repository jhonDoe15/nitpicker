import pino from 'pino';
const log = pino();
try { run(); } catch (e) { if (!e) { log(1); } }