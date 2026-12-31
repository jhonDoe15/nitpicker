package p;

import java.io.*;
import java.lang.reflect.*;

public class Few implements Serializable {
    private static final long serialVersionUID = 1;
    Object target;
    String name;
    Method method;
    java.util.List<String> names;

    private void readObject(ObjectInputStream in) throws Exception {
        in.defaultReadObject();
        name.length();
        name.length();
        in.readObject();
    }
}
