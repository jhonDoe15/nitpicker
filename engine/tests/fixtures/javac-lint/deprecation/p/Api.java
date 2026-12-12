package p;

import java.util.List;
import java.util.Map;

public class Api {
    @Deprecated
    public static final int LIMIT = 3;
    @Deprecated
    public static int count;
    @Deprecated(forRemoval = true)
    public static int gone;
    @Deprecated
    public Api() {}
    public Api(int size) {}
    @Deprecated(forRemoval = true)
    public Api(String name) {}
    @Deprecated
    public void label() {}
    @Deprecated
    public static void label(List<String> items, int... more) {}
    @Deprecated(since = "1", forRemoval = true)
    public <T extends Comparable<T>> T pick(Map<String, ? extends T> from, T[] all) { return null; }
    /** @deprecated use label */
    public void doc() {}
    public void fine() { label(); doc(); }
    @Deprecated
    public static class Nested {
        public void work() {}
    }
    public static class Holder {
        @Deprecated
        public void hold() {}
    }
    @Deprecated
    public interface Shape { default void draw() {} }
}
