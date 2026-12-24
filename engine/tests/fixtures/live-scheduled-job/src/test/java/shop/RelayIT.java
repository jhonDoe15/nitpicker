package shop;

import static org.assertj.core.api.Assertions.assertThat;
import static org.junit.jupiter.api.Assertions.assertDoesNotThrow;

import org.junit.jupiter.api.Test;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.context.SpringBootTest;
import org.springframework.transaction.annotation.Transactional;

@SpringBootTest
class RelayIT {
    @Autowired
    private Relay relay;

    @Autowired
    private EventRepository events;

    @Test
    void harmless() {
        assertDoesNotThrow(() -> relay.send());
        relay.send();
        assertThat(events.findById(1).getStatus()).isEqualTo("SENT");
    }

    @Test
    @Transactional
    void unseenByTheTimer() {
        assertThat(relay.send()).isEqualTo(1);
    }

    @Test
    void waits() throws Exception {
        assertThat(relay.send()).isEqualTo(1);
        Thread.sleep(100);
    }

    @Test
    void returnsWhatItSent() {
        int sent = relay.send();
        assertThat(sent).isEqualTo(1);
    }

    @Test
    void passesOverTheOtherRun() {
        relay.sendAlone();
        assertThat(events.findById(1).getStatus()).isEqualTo("SENT");
    }

    @Test
    void startsFromPending() {
        assertThat(events.findById(1).getStatus()).isEqualTo("PENDING");
        relay.sendWhenEnabled();
        assertThat(events.findById(1).getStatus()).isEqualTo("SENT");
    }

    @Test
    void timersThatDoNotFireInTheTest() {
        assertThat(relay.sendLate()).isEqualTo(1);
        assertThat(relay.sendAtNight()).isEqualTo(1);
        assertThat(relay.count()).isEqualTo(1);
    }
}
