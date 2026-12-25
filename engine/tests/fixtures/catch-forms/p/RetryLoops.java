package p;

import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

class RetryLoops {
    private static final Logger LOG = LoggerFactory.getLogger(RetryLoops.class);
    private int key;
    private boolean running = true;

    void triesUntilNoCollision(String trigger) {
        boolean collision = true;
        while (collision) {
            try {
                store(trigger);
                collision = false;
            } catch (IllegalStateException e) {
                key++;
            }
        }
    }

    void triesAtLeastOnce(String trigger) {
        boolean collision = true;
        do {
            try {
                store(trigger);
                collision = false;
            } catch (IllegalStateException e) {
                LOG.warn("collision, trying a new key", e);
            }
        } while (collision);
    }

    void triesUntilDone(String trigger) {
        boolean done = false;
        while (!done) {
            try {
                store(trigger);
                done = true;
            } catch (IllegalStateException e) {
                LOG.warn("not stored yet", e);
            }
        }
    }

    void serves() {
        while (running) {
            try {
                store("request");
                if (key > 3) {
                    running = false;
                }
            } catch (IllegalStateException e) { // swallowed
                LOG.debug("x", e);
            }
        }
    }

    void givesUpOnACollision(String trigger) {
        boolean collision = true;
        while (collision) {
            try {
                store(trigger);
                collision = false;
            } catch (IllegalStateException e) { // swallowed
                LOG.warn("collision", e);
                break;
            }
        }
    }

    void stopsTheLoopWhenItFails(String trigger) {
        boolean pending = true;
        while (pending) {
            try {
                store(trigger);
                pending = false;
            } catch (IllegalStateException e) { // swallowed
                LOG.warn("not stored", e);
                pending = false;
            }
        }
    }

    void goesOnAfterTheFirstSuccess(String trigger) {
        boolean first = false;
        while (!first) {
            try {
                store(trigger);
                first = false;
            } catch (IllegalStateException e) { // swallowed
                LOG.warn("not stored", e);
            }
        }
    }

    private void store(String trigger) {
        if (trigger.isEmpty()) {
            throw new IllegalStateException();
        }
    }
}
