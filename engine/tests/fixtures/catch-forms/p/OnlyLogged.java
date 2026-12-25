package p;

import java.io.IOException;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.nio.file.AccessDeniedException;
import java.util.ArrayList;
import java.util.List;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

class OnlyLogged {
    private static final Logger LOG = LoggerFactory.getLogger(OnlyLogged.class);
    private final List<String> problems = new ArrayList<>();
    private String lastProblem;

    void textFirst(String id) {
        try {
            sync(id);
        } catch (IOException e) { // swallowed
            String message = e.getMessage();
            LOG.error("sync of {} failed: {}", id, message);
        }
    }

    String causeFirst(String id) {
        try {
            return read(id);
        } catch (IOException e) { // swallowed
            Throwable cause = e.getCause() != null ? e.getCause() : e;
            LOG.warn("could not read {}", id, cause);
            return null;
        }
    }

    void builtText(String id) {
        try {
            sync(id);
        } catch (IOException e) { // swallowed
            StringBuilder text = new StringBuilder("sync failed: ");
            text.append(e.getMessage());
            LOG.error(text.toString());
        }
    }

    void stackAsText(String id) {
        try {
            sync(id);
        } catch (IOException e) { // swallowed
            StringWriter stack = new StringWriter();
            e.printStackTrace(new PrintWriter(stack));
            LOG.error(stack.toString());
        }
    }

    boolean messageOrClass(String id) {
        try {
            sync(id);
            return true;
        } catch (IOException e) { // swallowed
            if (e.getMessage() != null) {
                LOG.error("sync failed: {}", e.getMessage());
            } else {
                LOG.error("sync failed", e);
            }
            return false;
        }
    }

    void fluent(String id) {
        try {
            sync(id);
        } catch (IOException e) { // swallowed
            LOG.atError().setCause(e).addKeyValue("id", id).log("sync failed");
        }
    }

    String textIsReturned(String id) {
        try {
            return read(id);
        } catch (IOException e) {
            String message = e.getMessage();
            LOG.warn(message);
            return "failed: " + message;
        }
    }

    void textIsKept(String id) {
        try {
            sync(id);
        } catch (IOException e) {
            String message = id + ": " + e.getMessage();
            LOG.warn(message);
            problems.add(message);
        }
    }

    void textIsKeptInField(String id) {
        try {
            sync(id);
        } catch (IOException e) {
            lastProblem = e.getMessage();
        }
    }

    void sentToMonitoring(String id, Monitoring monitoring) {
        try {
            sync(id);
        } catch (IOException e) {
            String event = monitoring.capture(e);
            LOG.error("reported as {}", event);
        }
    }

    void expectedKind(String id) {
        try {
            sync(id);
        } catch (IOException e) {
            if (!(e instanceof AccessDeniedException)) {
                LOG.warn("could not sync {}", id, e);
            }
        }
    }

    void rethrowsOthers(String id) {
        try {
            sync(id);
        } catch (IOException e) {
            Throwable cause = e.getCause();
            if (cause instanceof IllegalStateException state) {
                throw state;
            }
            LOG.warn("could not sync {}", id, cause);
        }
    }

    private void sync(String id) throws IOException {
        read(id);
    }

    private String read(String id) throws IOException {
        throw new IOException(id + lastProblem);
    }

    interface Monitoring {
        String capture(Exception failure);
    }
}
