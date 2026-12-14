package state;

import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

class ConstantResetTest {
    private static final Map<String, String> KEYS = new ConcurrentHashMap<>();
    private static final Map<String, Object> REALM = new ConcurrentHashMap<>();
    private static final String DEFAULT = "d";
    private static int mode;

    @BeforeEach
    void setup() {
        KEYS.put("k", "v");
        KEYS.put("d", DEFAULT);
        mode = 0;
    }

    private static void resetRealm() {
        REALM.put("maxLifespan", 0);
        REALM.put("idle", -1);
    }

    @Test
    void a() {
        resetRealm();
        Realms.use(KEYS, REALM);
    }

    @Test
    void b() {
        resetRealm();
        Realms.use(KEYS, REALM, mode);
    }
}
