package app;

import org.springframework.stereotype.Component;
import org.springframework.transaction.annotation.Transactional;

@Component
class Proxied {
    @Transactional
    void write() {}

    static Proxied create() {
        return new Proxied();
    }
}
