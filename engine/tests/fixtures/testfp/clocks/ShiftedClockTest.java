package clocks;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.io.File;
import java.time.LocalDate;
import java.util.Date;
import org.junit.jupiter.api.Test;

class ShiftedClockTest {
    @Test
    void certificateWindow(File tmp) {
        File dir = new File(tmp, "junit-" + System.currentTimeMillis());
        Date notBefore = new Date(System.currentTimeMillis() - 1000L);
        Date notAfter = new Date(System.currentTimeMillis() + 60_000L);
        Certificates.make(dir, notBefore, notAfter);
    }

    @Test
    void localShifted() {
        long now = System.currentTimeMillis();
        Certificates.make(new Date(now - 1000L), new Date(now + 1000L * 60));
    }

    @Test
    void tomorrow() {
        Offers.validUntil(LocalDate.now().plusDays(1));
        Offers.since(new Date().getTime() - 86_400_000L);
    }

    @Test
    void expiryIsCompared() {
        assertEquals(java.time.Instant.now().plusSeconds(60), Offers.expires());
    }

    @Test
    void todayIsCompared() {
        Date today = new Date();
        assertEquals(today, Offers.today());
    }

    @Test
    void timeIsCompared() {
        long t = System.currentTimeMillis();
        assertEquals(t, Offers.time());
    }
}
