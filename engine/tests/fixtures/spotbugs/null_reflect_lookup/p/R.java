package p;
import java.lang.reflect.Field;
public class R {
    Field plain(Class<?> clazz, String name) throws NoSuchFieldException {
        Field f = clazz.getDeclaredField(name);
        if (name == null) {
            return null;
        }
        return f;
    }
    Field caught(Class<?> clazz, String name) {
        Field f = null;
        try {
            f = clazz.getDeclaredField(name);
        } catch (Exception e) {
            return null;
        }
        if (name == null) {
            return null;
        }
        return f;
    }
    Field caughtNsf(Class<?> clazz, String name) {
        Field f = null;
        try {
            f = clazz.getDeclaredField(name);
        } catch (NoSuchFieldException e) {
            return null;
        }
        if (name == null) {
            return null;
        }
        return f;
    }
    int other(String name) {
        int n = name.indexOf("a", 0);
        if (name == null) {
            return 0;
        }
        return n;
    }
    int otherCaught(String s, String name) {
        int n = 0;
        try {
            n = s.indexOf(name);
        } catch (Exception e) {
            return 1;
        }
        if (name == null) {
            return 0;
        }
        return n;
    }
}
