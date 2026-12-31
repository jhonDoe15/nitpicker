package p;

import java.io.*;

public class Implicit implements Serializable {
    private static final long serialVersionUID = 1;
    static final String PREFIX = "a";
    String text = "";

    private void readObject(ObjectInputStream in) throws Exception {
        try {
            in.defaultReadObject();
        } finally {
            text.length();
            text += "x";
        }
    }
}
