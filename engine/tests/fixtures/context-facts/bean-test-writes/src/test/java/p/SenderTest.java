package p;

import org.springframework.test.util.ReflectionTestUtils;

class SenderTest {
    void skipsTheBackoff() {
        Sender sender = new Sender();
        ReflectionTestUtils.setField(sender, "backoff", java.time.Duration.ZERO);
        ReflectionTestUtils.setField(sender, "limit", 2);
        ReflectionTestUtils.setField(sender, null, "cap", 2);
    }
}
