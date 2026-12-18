package p;

import org.springframework.boot.test.context.TestConfiguration;

@TestConfiguration
class TestStoreConfig {
    Object store() {
        return new Object();
    }
}
