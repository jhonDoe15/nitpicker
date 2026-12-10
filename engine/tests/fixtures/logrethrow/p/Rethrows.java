package p;

import java.io.IOException;
import java.util.logging.Level;
import org.apache.logging.log4j.LogManager;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public class Rethrows {
    private static final Logger LOG = LoggerFactory.getLogger(Rethrows.class);
    private static final org.apache.logging.log4j.Logger LOG4J = LogManager.getLogger(Rethrows.class);
    private static final java.util.logging.Logger JUL = java.util.logging.Logger.getLogger("p");

    void bareRethrow(String id) throws IOException {
        try {
            read(id);
        } catch (IOException e) {
            LOG.error("could not load {}", id, e);
            throw e;
        }
    }

    void wrapped(String id) {
        try {
            read(id);
        } catch (IOException e) {
            LOG.warn("could not load " + e.getMessage());
            throw new IllegalStateException(id, e);
        }
    }

    void otherLoggers(String id) {
        try {
            read(id);
        } catch (IOException e) {
            LOG4J.error(e);
            JUL.log(Level.SEVERE, "could not load", e);
            throw new IllegalStateException(id, e);
        }
    }

    void castRethrow(String id) throws Exception {
        try {
            read(id);
        } catch (IOException e) {
            LOG.error("could not load {}", e.getClass());
            throw (Exception) e;
        }
    }

    void logThenWork(String id) {
        try {
            read(id);
        } catch (IOException e) {
            LOG.error("could not load", e);
            cleanup();
            throw new IllegalStateException(id, e);
        }
    }

    void debugLog(String id) {
        try {
            read(id);
        } catch (IOException e) {
            LOG.debug("could not load", e);
            LOG.info("could not load {}", e.getMessage());
            throw new IllegalStateException(id, e);
        }
    }

    void logWithoutException(String id) {
        try {
            read(id);
        } catch (IOException e) {
            LOG.error("could not load {}", id);
            throw new IllegalStateException(id, e);
        }
    }

    void throwWithoutCause(String id) {
        try {
            read(id);
        } catch (IOException e) {
            LOG.error("could not load", e);
            throw new IllegalStateException(id);
        }
    }

    String logAndReturn(String id) {
        try {
            return read(id);
        } catch (IOException e) {
            LOG.error("could not load", e);
            return "";
        }
    }

    void throwBeforeLog(String id) {
        try {
            read(id);
        } catch (IOException e) {
            if (id.isEmpty()) {
                return;
            }
            throw new IllegalStateException(id, e);
        } finally {
            LOG.error("done");
        }
    }

    void conditionalThrow(String id) {
        try {
            read(id);
        } catch (IOException e) {
            LOG.error("could not load", e);
            if (id.isEmpty()) {
                throw new IllegalStateException(id, e);
            }
        }
    }

    void throwInLambda(String id) {
        try {
            read(id);
        } catch (IOException e) {
            LOG.error("could not load", e);
            Runnable fail = () -> {
                throw new IllegalStateException(id, e);
            };
            fail.run();
        }
    }

    void logInNestedBlock(String id) {
        try {
            read(id);
        } catch (IOException e) {
            if (!id.isEmpty()) {
                LOG.error("could not load", e);
            }
            throw new IllegalStateException(id, e);
        }
    }

    void otherException(String id) {
        try {
            read(id);
        } catch (IOException e) {
            LOG.error("could not load", e);
            throw new IllegalStateException(id, new IOException(id));
        }
    }

    private static void cleanup() {}

    private static String read(String id) throws IOException {
        if (id.isEmpty()) {
            throw new IOException(id);
        }
        return id;
    }
}
