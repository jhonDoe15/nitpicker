package p;

import java.io.*;
import java.lang.reflect.*;

public class Looped implements Serializable {
    private static final long serialVersionUID = 1;
    Object target;
    String name;
    Method method;
    java.util.List<String> names;

    private void readObject(ObjectInputStream in) throws Exception {
        in.defaultReadObject();
        for (String each : names) {
        }
    }
}
