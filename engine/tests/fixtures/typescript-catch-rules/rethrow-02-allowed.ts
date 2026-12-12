export function a() { try { run(); } catch (error) { logger.debug(error); throw error; } }
export function b() { try { run(); } catch (error) { logger.info({ err: error }); throw error; } }
export function c() { try { run(); } catch (error) { logger.error('failed'); throw error; } }
export function d() { try { run(); } catch (error) { logger.error(error); return fallback(); } }
export function e() { try { run(); } catch (error) { logger.error(error); if (retry) { throw error; } } }
export function f() { try { run(); } catch (error) { throw error; logger.error(error); } }
export function g() { try { run(); } catch (error) { logger.error(error); throw new Failure('x'); } }
export function h() { try { run(); } catch (error) { logger.error(error); setTimeout(() => { throw error; }); } }
export function i() { try { run(); } catch (error) { console.log(error); throw error; } }
export function j() { try { run(); } catch (error) { logger.error(error); res.status(500).send(); } }
export function k() { try { run(); } catch (error) { logger.error('failed'); throw new Failure('x', { cause: other }); } }
export function l() { try { run(); } catch (error) { audit.error(error); throw wrap(error); } }
export function m() { try { run(); } catch (error) { controller.error(error); throw error; } }
export function n() { try { run(); } catch (error) { subscriber.error(error); throw error; } }
