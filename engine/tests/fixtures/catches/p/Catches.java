package p;

import java.io.IOException;
import java.util.Optional;
import java.util.logging.Level;
import org.apache.logging.log4j.LogManager;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public class Catches {
    private static final Logger LOG = LoggerFactory.getLogger(Catches.class);
    private static final org.apache.logging.log4j.Logger LOG4J = LogManager.getLogger(Catches.class);
    private static final java.util.logging.Logger JUL = java.util.logging.Logger.getLogger("p");

    // Reported: only logs, with the exception.
    String logsWithException(String id) {
        try {
            return read(id);
        } catch (IOException e) {
            LOG.warn("could not load {}", id, e);
            return "";
        }
    }

    // Reported: only logs and uses the message inside the log call.
    String logsMessage(String id) {
        try {
            return read(id);
        } catch (IOException e) {
            LOG.error("could not load " + e.getMessage());
            return null;
        }
    }

    // Reported: Log4j 2 and java.util.logging calls, a default value.
    int otherLoggers(String id) {
        try {
            return read(id).length();
        } catch (IOException e) {
            LOG4J.error("could not load {}", id, e);
            JUL.log(Level.SEVERE, "could not load", e);
            return -1;
        }
    }

    // Reported: the stack trace is printed and nothing else happens.
    void prints(String id) {
        try {
            read(id);
        } catch (IOException e) {
            e.printStackTrace();
            System.err.println("failed: " + e);
        }
    }

    // Reported: an ignored-name catch with a statement is still swallowed.
    Optional<String> ignored(String id) {
        try {
            return Optional.of(read(id));
        } catch (IOException ignored) {
            return Optional.empty();
        }
    }

    // Reported: a throw of a new exception outside the catch does not count; the catch itself carries on.
    void nestedTry(String id) {
        try {
            try {
                read(id);
            } catch (IOException e) {
                LOG.debug("skipped");
            }
        } catch (IllegalStateException e) {
            throw e;
        }
    }

    // Not reported: rethrown with the cause.
    void wraps(String id) {
        try {
            read(id);
        } catch (IOException e) {
            LOG.warn("could not load", e);
            throw new IllegalStateException(id, e);
        }
    }

    // Not reported: the exception flows into a returned failure.
    Result failure(String id) {
        try {
            return new Result(read(id), null);
        } catch (IOException e) {
            LOG.warn("could not load", e);
            return new Result(null, e);
        }
    }

    // Not reported: the exception is used outside a log call.
    String message(String id) {
        try {
            return read(id);
        } catch (IOException e) {
            return e.getMessage();
        }
    }

    // Not reported: an error response.
    Object response(String id) {
        try {
            return read(id);
        } catch (IOException e) {
            LOG.warn("could not load", e);
            return ResponseEntity.status(500).build();
        }
    }

    // Not reported: an error response by a new entity.
    Object entity(String id) {
        try {
            return read(id);
        } catch (IOException e) {
            LOG.warn("could not load", e);
            return new ResponseEntity<>("failed", 500);
        }
    }

    // Not reported: the process exits.
    void exits(String id) {
        try {
            read(id);
        } catch (IOException e) {
            LOG.error("could not load");
            System.exit(1);
        }
    }

    // Not reported: an unqualified fail call.
    void fails(String id) {
        try {
            read(id);
        } catch (IOException e) {
            LOG.error("could not load");
            fail("could not load");
        }
    }

    // Not reported: an empty catch belongs to EmptyCatchBlock.
    void empty(String id) {
        try {
            read(id);
        } catch (IOException e) {
        }
    }

    // Not reported: the interrupt belongs to SwallowedInterrupt.
    void interrupted() {
        try {
            Thread.sleep(10);
        } catch (InterruptedException e) {
            LOG.warn("interrupted");
        }
    }

    // Not reported: a retry loop keeps trying until the try block returns.
    String retries(String id) {
        for (int attempt = 0; attempt < 3; attempt++) {
            try {
                return read(id);
            } catch (IOException e) {
                LOG.warn("retrying {}", id);
            }
        }
        throw new IllegalStateException(id);
    }

    // Reported: a loop without a return or break in the try block is not a retry.
    void eachItem(java.util.List<String> ids) {
        for (String id : ids) {
            try {
                read(id);
            } catch (IOException e) {
                LOG.warn("could not load {}", id, e);
            }
        }
    }

    // Reported: a throw inside a lambda does not leave the catch.
    String throwInLambda(String id) {
        try {
            return read(id);
        } catch (IOException e) {
            Runnable later = () -> {
                throw new IllegalStateException(id);
            };
            LOG.warn("could not load {}", id, e);
            return "";
        }
    }

    // Not reported: a qualified fail call throws.
    void qualifiedFail(String id) {
        try {
            read(id);
        } catch (IOException e) {
            Checks.fail("could not load " + id);
        }
    }

    // Not reported: an assertion in a catch throws.
    void assertion(String id) {
        try {
            read(id);
        } catch (IOException e) {
            Checks.assertTrue(false);
        }
    }

    // Not reported: a server error response.
    Object serverError(String id) {
        try {
            return read(id);
        } catch (IOException e) {
            return Responses.serverError();
        }
    }

    // Not reported: an error status set on the response.
    void setsStatus(Exchange exchange, String id) {
        try {
            read(id);
        } catch (IOException e) {
            exchange.setStatusCode(500);
        }
    }

    interface Exchange {
        void setStatusCode(int code);
    }

    static final class Checks {
        static void fail(String message) {
            throw new AssertionError(message);
        }

        static void assertTrue(boolean condition) {
            if (!condition) {
                throw new AssertionError();
            }
        }
    }

    static final class Responses {
        static Object serverError() {
            return "500";
        }
    }

    private static void fail(String message) {
        throw new AssertionError(message);
    }

    private static String read(String id) throws IOException {
        if (id.isEmpty()) {
            throw new IOException(id);
        }
        return id;
    }

    record Result(String value, Exception failure) {}

    static class ResponseEntity<T> {
        ResponseEntity(T body, int status) {}

        static ResponseEntity<Void> status(int code) {
            return null;
        }
    }
}
