package p;

import java.io.*;
import java.lang.reflect.*;

public class Unserializable implements InvocationHandler {
    private static final long serialVersionUID = 1;
    Object target;
    String name;
    Method method;
    java.util.List<String> names;

    private void readObject(ObjectInputStream in) throws Exception {
        name.length();
        name.length();
        name.length();
        name.length();
    }

    public Object invoke(Object proxy, Method called, Object[] args) {
        return null;
    }
}
