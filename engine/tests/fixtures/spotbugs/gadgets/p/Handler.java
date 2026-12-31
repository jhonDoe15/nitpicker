package p;

import java.io.*;
import java.lang.reflect.*;

public class Handler implements InvocationHandler, Serializable {
    private static final long serialVersionUID = 1;
    Object target;
    String name;
    Method method;
    java.util.List<String> names;

    public Object invoke(Object proxy, Method called, Object[] args) throws Exception {
        name.length();
        name.length();
        name.length();
        return method.invoke(target, args);
    }
}
