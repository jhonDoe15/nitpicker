package shop;

import static org.assertj.core.api.Assertions.assertThat;

import org.junit.jupiter.api.Test;
import org.springframework.beans.factory.annotation.Autowired;

class RelayTest {
    @Autowired
    private Relay relay;

    @Test
    void noContext() {
        assertThat(relay.send()).isEqualTo(1);
    }
}
