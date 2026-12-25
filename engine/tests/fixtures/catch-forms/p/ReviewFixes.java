package p;

import java.io.IOException;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

abstract class ReviewFixes {
    private static final Logger LOG = LoggerFactory.getLogger(ReviewFixes.class);
    private final StringWriter errors = new StringWriter();
    private final Map<String, List<String>> byId = new java.util.HashMap<>();
    private String status;
    private String text;
    private int failed;

    void fetchedWriter(javax.servlet.http.HttpServletResponse response) {
        try {
            run();
        } catch (IOException e) {
            PrintWriter w = response.getWriter();
            w.println(e.getMessage());
        }
    }

    void fetchedList(String id) {
        try {
            run();
        } catch (IOException e) {
            List<String> l = byId.computeIfAbsent(id, k -> new ArrayList<>());
            l.add(e.getMessage());
        }
    }

    void writerOverOutside() {
        try {
            run();
        } catch (IOException e) {
            PrintWriter w = new PrintWriter(errors);
            e.printStackTrace(w);
            status = "Error: " + errors;
        }
    }

    void ownList() {
        try {
            run();
        } catch (IOException e) { // swallowed
            List<String> l = new ArrayList<>();
            l.add(e.getMessage());
            LOG.warn("failed {}", l);
        }
    }

    void ownWriter() {
        try {
            run();
        } catch (IOException e) { // swallowed
            StringWriter trace = new StringWriter();
            PrintWriter w = new PrintWriter(trace);
            e.printStackTrace(w);
            LOG.warn("failed {}", trace);
        }
    }

    private void countsInField(Exception e) {
        LOG.warn("x", e);
        failed++;
    }

    void counted() {
        try {
            run();
        } catch (IOException e) {
            countsInField(e);
        }
    }

    private boolean tell(Exception e) {
        return listener.accept(e);
    }

    private void asksInCondition(Exception e) {
        if (!tell(e)) {
            LOG.debug("nobody listened", e);
        }
    }

    private void asksInLocal(Exception e) {
        boolean ok = tell(e);
        LOG.debug("told {}", ok);
    }

    private void guarded(Exception e) {
        if (LOG.isDebugEnabled()) {
            LOG.debug("failed " + e.getClass().getSimpleName(), e);
        }
    }

    void condition() {
        try {
            run();
        } catch (IOException e) {
            asksInCondition(e);
        }
    }

    void local() {
        try {
            run();
        } catch (IOException e) {
            asksInLocal(e);
        }
    }

    void predicates() {
        try {
            run();
        } catch (IOException e) { // swallowed
            guarded(e);
        }
    }

    void handleStringCast(String body) {}

    private void drop(String body) {}

    void overridable() {
        try {
            run();
        } catch (IOException e) {
            handleStringCast(e.getMessage());
        }
    }

    void sealedEmpty() {
        try {
            run();
        } catch (IOException e) { // swallowed
            drop(e.getMessage());
        }
    }

    void defaultList(String id) {
        try {
            run();
        } catch (IOException e) { // swallowed
            LOG.warn("failed", e);
            rows = Lists.newArrayList();
        }
    }

    void defaultCharset() {
        try {
            run();
        } catch (IOException e) { // swallowed
            LOG.warn("failed", e);
            charset = Charset.forName("UTF-8");
        }
    }

    void listedAsInvalid(List<String> invalidRows, List<String> skipped, String row) {
        try {
            run();
        } catch (IOException e) {
            invalidRows.add(row);
        }
        try {
            run();
        } catch (IOException e) {
            skipped.add(row);
        }
    }

    void listener() {
        try {
            run();
        } catch (IOException e) {
            listener.onUploadFailed();
        }
    }

    Runnable nested() {
        return new Runnable() {
            public void run() {
                try {
                    ReviewFixes.this.run();
                } catch (IOException e) { // swallowed
                    logOnly(e);
                }
            }
        };
    }

    private void logOnly(Exception e) {
        LOG.warn("failed", e);
    }

    void rootCause() {
        try {
            run();
        } catch (IOException e) { // swallowed
            Throwable t = e;
            while (t.getCause() != null) {
                t = t.getCause();
            }
            LOG.warn("failed", t);
        }
    }

    void answered(java.io.OutputStream out) {
        try {
            run();
        } catch (IOException e) {
            Reply reply = new Reply(e.getMessage());
            reply.write(out);
        }
    }

    private void skipsMissing(Exception e) {
        if (e instanceof java.io.FileNotFoundException) {
            return;
        }
        LOG.warn("x", e);
    }

    protected void onUnhandled(Exception e) {
        LOG.warn("x", e);
    }

    void kinds() {
        try {
            run();
        } catch (IOException e) {
            skipsMissing(e);
        }
        try {
            run();
        } catch (IOException e) {
            logOrRethrow(e);
        }
        try {
            run();
        } catch (IOException e) {
            onUnhandled(e);
        }
    }

    void statusOfAnother() {
        try {
            run();
        } catch (IOException e) {
            StatusManager manager = getContext().getStatusManager();
            manager.add(new ErrorStatus("x", e));
        }
    }

    void leaves(System sys) {
        try {
            run();
        } catch (IOException e) {
            LOG.error("x", e);
            sys.exit(1);
        }
    }

    void retries() {
        boolean done = false;
        int n = 0;
        while (!done && n < 3) {
            try {
                run();
                done = true;
            } catch (IOException e) { // swallowed
                LOG.debug("try", e);
            }
            n++;
        }
    }

    private void skipsAbort(Exception e) {
        if (isAbort(e)) {
            return;
        }
        LOG.warn("x", e);
    }

    private void skipsCode(java.sql.SQLException e) {
        if (e.getErrorCode() == 7) {
            return;
        }
        LOG.warn("x", e);
    }

    private void skipsState(java.sql.SQLException e) {
        if ("23505".equals(e.getSQLState())) {
            LOG.debug("dup");
        } else {
            LOG.warn("x", e);
        }
    }

    private void chatty(Exception e) {
        if (LOG.isWarnEnabled() && e != null && e.getMessage() != null) {
            LOG.warn("x", e);
        }
    }

    void toldByHelper() {
        try {
            run();
        } catch (IOException e) {
            skipsAbort(e);
        }
        try {
            query();
        } catch (java.sql.SQLException e) {
            skipsCode(e);
        }
        try {
            query();
        } catch (java.sql.SQLException e) {
            skipsState(e);
        }
        try {
            run();
        } catch (IOException e) { // swallowed
            chatty(e);
        }
    }

    private void guardedByState(Exception e) {
        if (noSchedulerAvailable()) {
            return;
        }
        LOG.warn("x", e);
    }

    abstract boolean noSchedulerAvailable();

    void guardedHelper() {
        try {
            run();
        } catch (IOException e) { // swallowed
            guardedByState(e);
        }
    }

    void serves() {
        boolean running = true;
        while (running) {
            try {
                run();
                if (stop()) {
                    running = false;
                }
            } catch (IOException e) { // swallowed
                LOG.debug("x", e);
            }
        }
    }

    void givesUp() {
        boolean done = false;
        int n = 0;
        while (!done && n < 3) {
            try {
                run();
                done = true;
            } catch (IOException e) { // swallowed
                LOG.error("x", e);
                break;
            }
            n++;
        }
    }

    abstract boolean stop();

    abstract void query() throws java.sql.SQLException;

    abstract void run() throws IOException;
}
