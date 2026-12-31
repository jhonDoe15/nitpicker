import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;

import org.junit.jupiter.api.Test;

class ArraysTest {
    private static void compare(Object[] expected, Object actual) {
        assertArrayEquals(expected, assertInstanceOf(expected.getClass(), actual));
    }

    @Test
    void comparesArrays() {
        String[] names = {"a"};
        assertArrayEquals(names, assertInstanceOf(names.getClass(), names));
        compare(names, names.clone());
    }
}

class LocalBeans {
    void declare() {
        class Kept implements java.io.Serializable {}
        class Style extends java.util.ArrayList<String> {}
        class Lost {}
    }
}
