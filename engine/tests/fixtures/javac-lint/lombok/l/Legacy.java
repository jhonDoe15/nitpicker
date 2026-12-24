package l;

import java.util.List;

public class Legacy {
    @Deprecated
    public static final int LIMIT = 3;

    @Deprecated
    public int old;

    @Deprecated
    public static String name() {
        return "";
    }

    @Deprecated(forRemoval = true)
    public static void gone() {}

    public static int count(List<String> names) {
        return names.size();
    }
}
