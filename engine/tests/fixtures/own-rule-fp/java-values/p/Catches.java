package p;

import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

class Catches {
    private static final Logger log = LoggerFactory.getLogger(Catches.class);

    static class OrderValidationException extends RuntimeException {
    }

    String answered(Runnable work) {
        try {
            work.run();
        } catch (IllegalArgumentException e) {
            log.warn("rejected: {}", e.getMessage());
            return badRequest(e.getMessage());
        } catch (OrderValidationException e) {
            log.warn("invalid: {}", e.getMessage());
            return badRequest(e.getMessage());
        } catch (Exception e) {
            log.error("failed", e);
            return serverError("failed");
        }
        return "ok";
    }

    String noSibling(Runnable work) {
        try {
            work.run();
        } catch (IllegalArgumentException e) {
            log.warn("rejected: {}", e.getMessage()); // reported
            return badRequest(e.getMessage());
        }
        return "ok";
    }

    String silentSibling(Runnable work) {
        try {
            work.run();
        } catch (IllegalArgumentException e) {
            log.warn("rejected: {}", e.getMessage()); // reported
            return badRequest(e.getMessage());
        } catch (Exception e) {
            return serverError("failed");
        }
        return "ok";
    }

    String unanswered(Runnable work) {
        try {
            work.run();
        } catch (IllegalArgumentException e) {
            log.warn("rejected: {}", e.getMessage()); // reported
            return "no";
        } catch (Exception e) {
            log.error("failed", e);
        }
        return "ok";
    }

    String otherType(Runnable work) {
        try {
            work.run();
        } catch (IllegalStateException e) {
            log.warn("broken: {}", e.getMessage()); // reported
            return badRequest(e.getMessage());
        } catch (Exception e) {
            log.error("failed", e);
        }
        return "ok";
    }

    String answeredAsServerError(Runnable work) {
        try {
            work.run();
        } catch (IllegalArgumentException e) {
            log.warn("broken: {}", e.getMessage()); // reported
            return serverError(e.getMessage());
        } catch (Exception e) {
            log.error("failed", e);
        }
        return "ok";
    }

    String oneAnswer(Runnable work, boolean loud) {
        try {
            work.run();
        } catch (IllegalArgumentException e) {
            log.warn("rejected: {}", e.getMessage()); // reported
            if (loud) {
                return badRequest(e.getMessage());
            }
            return null;
        } catch (Exception e) {
            log.error("failed", e);
        }
        return "ok";
    }

    String numberedServerError(Runnable work) {
        try {
            work.run();
        } catch (IllegalArgumentException e) {
            log.warn("broken: {}", e.getMessage()); // reported
            return status(500, e.getMessage());
        } catch (Exception e) {
            log.error("failed", e);
        }
        return "ok";
    }

    String debugSibling(Runnable work, java.util.logging.Logger jul) {
        try {
            work.run();
        } catch (IllegalArgumentException e) {
            log.warn("rejected: {}", e.getMessage()); // reported
            return badRequest(e.getMessage());
        } catch (Exception e) {
            jul.log(java.util.logging.Level.FINE, "failed", e);
        }
        return "ok";
    }

    String status(int code, String message) {
        return message;
    }

    String badRequest(String message) {
        return message;
    }

    String serverError(String message) {
        return message;
    }
}
