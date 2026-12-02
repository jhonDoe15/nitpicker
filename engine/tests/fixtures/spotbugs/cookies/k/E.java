package k;
import javax.servlet.http.*;

public class E {
    void dropped() {
        try {
        } catch (RuntimeException ex) {
            Cookie z = new Cookie("a", "b");
        }
    }
    void kept() {
        try {
            Thread.yield();
        } catch (RuntimeException ex) {
            Cookie z = new Cookie("a", "b");
            z.setSecure(true);
        }
    }
}
