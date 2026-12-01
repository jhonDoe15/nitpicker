package p;
import java.lang.reflect.Field;
/** A reflective lookup that throws for a null name is not a dereference of the name as far as SpotBugs is concerned. */
public class L {
    Field c1(Class<?> clazz, String name) throws NoSuchFieldException {
        Field f = clazz.getDeclaredField(name);
        if (name == null) {
            return null;
        }
        return f;
    }
}
