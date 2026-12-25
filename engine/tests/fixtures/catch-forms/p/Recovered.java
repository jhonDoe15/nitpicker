package p;

import java.io.IOException;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Properties;
import java.util.Set;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

class Recovered {
    private static final Logger LOG = LoggerFactory.getLogger(Recovered.class);

    String secondSource(String id) {
        String text;
        try {
            text = fromNetwork(id);
        } catch (IOException e) {
            LOG.debug("network failed, reading the cache", e);
            text = fromCache(id);
        }
        return text;
    }

    Class<?> secondLoader(String name) throws ClassNotFoundException {
        Class<?> type = null;
        try {
            type = Class.forName(name, true, Thread.currentThread().getContextClassLoader());
        } catch (ClassNotFoundException e) {
            type = Class.forName(name);
        }
        return type;
    }

    List<String> collects(List<String> ids) {
        List<String> failed = new ArrayList<>();
        Set<String> rejected = new HashSet<>();
        for (String id : ids) {
            try {
                fromNetwork(id);
            } catch (IOException e) {
                LOG.warn("skipping {}", id, e);
                failed.add(id);
            }
            try {
                fromNetwork(id);
            } catch (IOException e) {
                rejected.add(id);
            }
        }
        failed.addAll(rejected);
        return failed;
    }

    void tellsTheJob(Job job, String id) {
        try {
            fromNetwork(id);
        } catch (IOException e) {
            LOG.error("job {} failed", id, e);
            job.complete(id, Outcome.ERROR);
        }
    }

    void tellsTheListener(Job job, String id) {
        try {
            fromNetwork(id);
        } catch (IOException e) {
            job.onFailure(id);
        }
    }

    String defaultText(String id) {
        String text;
        try {
            text = fromNetwork(id);
        } catch (IOException e) { // swallowed
            text = getDefaultText();
        }
        return text;
    }

    String emptyText(String id) {
        String text;
        try {
            text = fromNetwork(id);
        } catch (IOException e) { // swallowed
            LOG.error("could not read {}", id, e);
            text = "";
        }
        return text;
    }

    Properties emptyObject(String id) {
        Properties settings;
        try {
            settings = new Properties();
            settings.setProperty("text", fromNetwork(id));
        } catch (IOException e) { // swallowed
            settings = new Properties();
        }
        return settings;
    }

    void forgets(String id, List<String> seen) {
        try {
            fromNetwork(id);
        } catch (IOException e) { // swallowed
            seen.add(id);
        }
    }

    void saysItWorked(Job job, String id) {
        try {
            fromNetwork(id);
        } catch (IOException e) { // swallowed
            job.complete(id, Outcome.DONE);
        }
    }

    private String getDefaultText() {
        return "none";
    }

    private String fromCache(String id) {
        return id;
    }

    private String fromNetwork(String id) throws IOException {
        throw new IOException(id);
    }

    enum Outcome { DONE, ERROR }

    interface Job {
        void complete(String id, Outcome outcome);

        void onFailure(String id);
    }
}
