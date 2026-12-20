package p;

import java.time.Duration;
import org.springframework.stereotype.Component;

@Component
class Sender {
    private Duration backoff = Duration.ofSeconds(5);
    private int retries = 3;
    private int limit = 1;
    private int cap = 1;

    void setLimit(int value) {
        limit = value;
    }

    Duration backoff() {
        return backoff;
    }

    int retries() {
        return retries;
    }
}
