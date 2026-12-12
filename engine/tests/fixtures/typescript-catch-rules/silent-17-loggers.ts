export function f0() { try { run(); } catch (error) { subscriber.error(error); } }
export function f1() { try { run(); } catch (error) { controller.error(error); } }
export function f2() { try { run(); } catch (error) { this.logger.error(error.message); } }
export function f3() { try { run(); } catch (error) { LOG.error(error); } }
export function f4() { try { run(); } catch (error) { appLogger.warn(error); } }
export function f5() { try { run(); } catch (error) { getLogger().error(error); } }
export function f6() { try { run(); } catch (error) { audit.warn(error); } }
