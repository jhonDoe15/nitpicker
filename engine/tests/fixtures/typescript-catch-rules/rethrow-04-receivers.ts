export function a() { try { save(); } catch (e) { dialog.error(e); throw e; } }
export function b() { try { save(); } catch (e) { catalog.warn('x', e); throw e; } }
export function c() { try { save(); } catch (e) { blog.error(e); throw e; } }
export function d() { try { save(); } catch (e) { console.error(e); throw e; } }
export function f() { try { save(); } catch (e) { logger.error(e); throw e; } }
export function g() { try { save(); } catch (e) { auditLog.warn(e); throw e; } }
export function h() { try { save(); } catch (e) { HTTPLogger.error(e); throw e; } }
export function i() { try { save(); } catch (e) { this.log.error(e); throw e; } }
export function j() { try { save(); } catch (e) { logger2.error(e); throw e; } }
