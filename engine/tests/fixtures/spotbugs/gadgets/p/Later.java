package p;

import java.io.*;
import java.lang.reflect.*;

public class Later implements Serializable {
    private static final long serialVersionUID = 1;
    Object target;
    String name;
    Method method;
    java.util.List<String> names;

    static {
        Math.abs(1);
    }

    private void readObject(ObjectInputStream in) throws Exception {
        new Object();
        new Object();
        new Object();
        new Object();
    }
}
