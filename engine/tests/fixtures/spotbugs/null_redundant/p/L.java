package p;
import java.lang.reflect.Field;
/** A reflective lookup starts by requiring a non-null name, so a later null test of the name is redundant. */
public class L {
    Field c1(Class<?> clazz, String name) throws NoSuchFieldException {
        Field f = clazz.getDeclaredField(name);
        if (name == null) {
            return null;
        }
        return f;
    }
}
