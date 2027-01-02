package p;

import java.io.*;

public class Resolves implements Serializable {
    private static final long serialVersionUID = 1;
    Class<?> kind = Object.class;

    private Object readResolve() throws Exception {
        return kind.getDeclaredConstructor().newInstance().toString().trim();
    }
}
