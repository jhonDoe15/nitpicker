package p;

import java.security.KeyPairGenerator;
import java.security.SecureRandom;
import java.util.Random;

public class K {
    void stored() {
        byte[] iv = new byte[16];
        Random rr = new SecureRandom();
        rr.nextBytes(iv);
    }

    void someNull(boolean b) throws Exception {
        KeyPairGenerator g = null;
        if (b) {
            g = KeyPairGenerator.getInstance("RSA");
        }
        g.initialize(512);
    }
}
