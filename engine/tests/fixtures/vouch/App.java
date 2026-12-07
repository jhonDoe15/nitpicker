package vouch;

import java.io.StringReader;
import java.util.List;

public class App {
    private final int limit = 3;

    void run(List<String> names) {
        names.forEach(name -> System.out.println(name));
        try (StringReader reader = new StringReader("x")) {
            System.out.println(reader.read());
        } catch (Exception failure) {
            System.out.println(failure);
        }
    }
}
