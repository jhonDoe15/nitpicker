package p;

import java.util.regex.Pattern;

public class Named {
    static final Pattern P = Pattern.compile("a");
    String name;

    void shadowed(String name) {
        P.matcher(name);
        this.name.replace("a", "b");
    }

    void field(String name) {
        P.matcher(this.name);
        name.replace("a", "b");
    }

    void same() {
        P.matcher(name);
        this.name.replace("a", "b");
    }
}
