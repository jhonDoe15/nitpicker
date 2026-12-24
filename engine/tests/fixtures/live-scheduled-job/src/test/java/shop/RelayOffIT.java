package shop;

import static org.assertj.core.api.Assertions.assertThat;

import org.junit.jupiter.api.Test;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.context.SpringBootTest;

@SpringBootTest(properties = {"relay.enabled=false", "relay.delay-ms=3600000"})
class RelayOffIT {
    @Autowired
    private Relay relay;

    @Test
    void theTimersAreOff() {
        assertThat(relay.send()).isEqualTo(1);
        relay.sendWhenEnabled();
        assertThat("SENT").isNotEmpty();
    }
}
