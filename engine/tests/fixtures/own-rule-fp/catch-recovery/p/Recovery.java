package p;

import java.io.IOException;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public class Recovery {
    private static final Logger LOG = LoggerFactory.getLogger(Recovery.class);

    Class<?> fallback(String name) {
        try {
            return Class.forName(name);
        } catch (ClassNotFoundException e) {
            return fallbackLookup(name);
        }
    }

    void exits() {
        try {
            run();
        } catch (IOException e) {
            LOG.error("failed", e);
            cleanup();
            Exit.exit(1);
        }
    }

    void halts() {
        try {
            run();
        } catch (IOException e) {
            Runtime.getRuntime().halt(1);
        }
    }

    String logsOnly(String id) {
        try {
            run();
            return id;
        } catch (IOException e) {
            LOG.warn("x", e);
            return null;
        }
    }

    String defaultValue(String id) {
        try {
            run();
            return id;
        } catch (IOException e) {
            LOG.warn("could not load {}", describe(id), e);
            return String.valueOf(id.isEmpty());
        }
    }

    String logsThroughHelpers(String id) {
        try {
            run();
            return id;
        } catch (IOException e) {
            logFailure(id);
            return useDefault();
        }
    }

    private void logFailure(String id) {}

    private String useDefault() {
        return "";
    }

    private String describe(String id) {
        return id;
    }

    private Class<?> fallbackLookup(String name) {
        return Object.class;
    }

    private void cleanup() {}

    private void run() throws IOException {}

    static final class Exit {
        static void exit(int code) {}
    }
}
