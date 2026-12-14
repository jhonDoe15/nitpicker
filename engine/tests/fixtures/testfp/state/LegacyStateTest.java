package state;

import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import org.junit.jupiter.api.Test;

class LegacyStateTest {
    private static boolean legacy;
    private static String user;
    private static int counter;
    private static final Map<String, String> KEYS = new ConcurrentHashMap<>();

    @Test
    void randomValue() {
        KEYS.put("k", UUID.randomUUID().toString());
    }

    @Test
    void counts() {
        counter++;
    }

    private static void initLegacy() {
        legacy = true;
    }

    @Test
    void usesLegacy() {
        initLegacy();
    }

    @Test
    void resetPasswordSendsMail() {
        user = "reset";
    }

    @Test
    void readsLegacy() {
        Realms.use(legacy, user, counter, KEYS);
    }
}
