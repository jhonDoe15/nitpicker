package p;

import java.io.IOException;
import lombok.extern.slf4j.Slf4j;
import org.apache.commons.logging.Log;
import org.apache.commons.logging.LogFactory;

@Slf4j
class OtherLoggers {
    private static final Log COMMONS = LogFactory.getLog(OtherLoggers.class);

    void commonsLogging(String id) {
        try {
            sync(id);
        } catch (IOException e) { // swallowed
            COMMONS.error("sync failed", e);
        }
    }

    void guardedCommonsLogging(String id) {
        try {
            sync(id);
        } catch (IOException e) { // swallowed
            if (COMMONS.isDebugEnabled()) {
                COMMONS.debug("sync failed", e);
            } else {
                COMMONS.warn("sync failed: " + e.getMessage());
            }
        }
    }

    void lombok(String id) {
        try {
            sync(id);
        } catch (IOException e) { // swallowed
            log.error("sync failed", e);
        }
    }

    void localLogger(String id) {
        try {
            sync(id);
        } catch (IOException e) { // swallowed
            Log local = LogFactory.getLog("sync");
            local.error("sync failed", e);
        }
    }

    void notALogger(String id, Form form) {
        try {
            sync(id);
        } catch (IOException e) {
            form.error("sync failed", e);
        }
    }

    private void sync(String id) throws IOException {
        throw new IOException(id);
    }

    interface Form {
        void error(String text, Exception failure);
    }
}
