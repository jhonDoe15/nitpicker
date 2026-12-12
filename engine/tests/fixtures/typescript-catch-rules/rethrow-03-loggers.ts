export function f0() { try { run(); } catch (error) { appLogger.error(error); throw error; } }
export function f1() { try { run(); } catch (error) { this.logger.warn(error); throw error; } }
export function f2() { try { run(); } catch (error) { req.log.error(error); throw error; } }
export function f3() { try { run(); } catch (error) { LOG.fatal(error); throw error; } }
export function f4() { try { run(); } catch (error) { getLogger().error(error); throw error; } }
export function f5() { try { run(); } catch (error) { audit.warn(error); throw error; } }
export function f6() { try { run(); } catch (error) { controller.error(error); throw error; } }
