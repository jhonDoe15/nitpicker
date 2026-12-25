package p;

import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

class LogHelpers {
    private static final Logger LOG = LoggerFactory.getLogger(LogHelpers.class);
    private final List<Exception> lost = new ArrayList<>();

    void ownHelper(String id) {
        try {
            sync(id);
        } catch (IOException e) { // swallowed
            report(id, e);
        }
    }

    void helperOfHelper(String id) {
        try {
            sync(id);
        } catch (IOException e) { // swallowed
            this.warnAbout(e);
        }
    }

    void helperGetsText(String id) {
        try {
            sync(id);
        } catch (IOException e) { // swallowed
            report(e.getMessage());
        }
    }

    String helperThenDefault(String id) {
        try {
            sync(id);
            return id;
        } catch (IOException e) { // swallowed
            report(id, e);
            return "";
        }
    }

    void helperOutOfSight(String id) {
        try {
            sync(id);
        } catch (IOException e) { // swallowed
            Problems.logFailure(id, e);
        }
    }

    void keepsIt(String id) {
        try {
            sync(id);
        } catch (IOException e) {
            remember(e);
        }
    }

    void logsAndKeepsIt(String id) {
        try {
            sync(id);
        } catch (IOException e) {
            logAndRemember(e);
        }
    }

    void overloadKeepsIt(String id) {
        try {
            sync(id);
        } catch (IOException e) {
            report(e);
        }
    }

    void ownNameWins(String id) {
        try {
            sync(id);
        } catch (IOException e) {
            logFatal(e);
        }
    }

    void doesMoreOutOfSight(String id) {
        try {
            sync(id);
        } catch (IOException e) {
            Problems.logAndExit(e);
        }
    }

    void notALog(String id) {
        try {
            sync(id);
        } catch (IOException e) {
            Problems.logout(e);
        }
    }

    private void report(String id, Exception failure) {
        String text = failure.getMessage();
        LOG.error("{}: {}", id, text);
    }

    private void report(String text) {
        LOG.error(text);
    }

    private void report(Exception failure) {
        LOG.error("failed", failure);
        lost.add(failure);
    }

    private void warnAbout(Exception failure) {
        report("unknown", failure);
    }

    private void remember(Exception failure) {
        lost.add(failure);
    }

    private void logAndRemember(Exception failure) {
        LOG.error("failed", failure);
        remember(failure);
    }

    private void logFatal(Exception failure) {
        LOG.error("fatal", failure);
        throw new IllegalStateException(failure);
    }

    private void sync(String id) throws IOException {
        throw new IOException(id);
    }
}
