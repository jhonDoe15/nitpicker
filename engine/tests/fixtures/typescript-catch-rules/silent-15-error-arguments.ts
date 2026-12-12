export function f0() { try { run(); } catch (error) { cb(new Error('x')); } }
export function f1() { try { run(); } catch (error) { subscriber.error(new Error('x')); } }
export function f2() { try { run(); } catch (error) { logger.error(new Error('x')); } }
export function f3() { try { run(); } catch (error) { req.log.warn('x', new Error('x')); } }
export function f4() { try { run(); } catch (error) { cb(new Date()); } }
