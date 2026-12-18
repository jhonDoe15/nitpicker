package p;

import java.io.IOException;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

class Worker {
    private static final Logger log = LoggerFactory.getLogger(Worker.class);

    void stop() {
        try {
            Thread.sleep(10);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            log.warn("stopping");
        }
    }

    void swallow() {
        try {
            Thread.sleep(10);
        } catch (InterruptedException e) {
            log.warn("stopping");
        }
    }

    void read() {
        try {
            load();
        } catch (IOException e) {
            Thread.currentThread().interrupt();
            log.error("could not load");
        }
    }

    void either() {
        try {
            Thread.sleep(10);
            load();
        } catch (InterruptedException | IOException e) {
            Thread.currentThread().interrupt();
            log.error("failed");
        }
    }

    private void load() throws IOException {
    }
}
