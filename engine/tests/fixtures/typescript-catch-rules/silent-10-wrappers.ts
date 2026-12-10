export function a() { try { run(); } catch (error) { logger.warn(String(error), (error as Error).message); } }
export function b() { try { run(); } catch (error) { appLogger.warn(error?.message, { error }); } }
export function c() { try { run(); } catch (error) { console.warn(format(error)); } }
export function d() { try { run(); } catch (error) { logger.debug(error); } }
export function e() { try { run(); } catch (error) { error.report(); } }
export function f() { try { run(); } catch (error) { error.log('x'); } }
export function g() { try { run(); } catch (error) { typeof error; } }
export function h() { try { run(); } catch (error) { void error.message; } }
export function i() { try { run(); } catch (error) { log(error); } }
export function j() { try { run(); } catch (error) { logger['warn'](error); } }
export function k() { try { run(); } catch (error) { console[level](error); } }
