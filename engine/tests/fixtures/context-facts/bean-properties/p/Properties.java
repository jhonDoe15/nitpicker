package p;

import org.springframework.boot.context.properties.ConfigurationProperties;
import org.springframework.stereotype.Component;

@Component
@ConfigurationProperties("app")
class Properties {
    private int size;
    private int retries;

    public void setSize(int size) {
        this.size = size;
    }

    public void setRetries(int retries) {
        this.retries = retries;
    }

    void reset() {
        retries = 0;
    }
}
