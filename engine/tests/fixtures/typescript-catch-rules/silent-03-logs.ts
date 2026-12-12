export function a() { try { run(); } catch (error) { logger.warn('using fallback'); } }
export function b() { try { run(); } catch (error) { logger.error({ err: error }, 'failed'); } }
export function c() { try { run(); } catch (error) { console.error(error); } }
export function d() { try { run(); } catch (error) { console.log(error.message); } }
export function e() { try { run(); } catch (error) { this.log.fatal(error); } }
export function f() { try { run(); } catch (error) { logger?.info(`failed ${error}`); } }
