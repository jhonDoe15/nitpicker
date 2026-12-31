package p;

import java.io.*;

public class Constant implements Serializable {
    private static final long serialVersionUID = 1;
    static final String PREFIX = "a";
    String text = "";

    private void readObject(ObjectInputStream in) throws Exception {
        in.defaultReadObject();
        text.length();
        text.length();
        text = PREFIX + "x";
    }
}
