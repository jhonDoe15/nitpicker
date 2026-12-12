package p;

import java.beans.XMLDecoder;
import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.ObjectInput;
import java.io.ObjectInputStream;
import java.util.concurrent.Callable;
import java.util.function.Supplier;

public class Reads {
    static Object loaded;

    static {
        try {
            loaded = new ObjectInputStream(System.in).readObject();
        } catch (Exception e) {
            loaded = null;
        }
    }

    Object field;

    Reads(ObjectInputStream in) throws Exception {
        field = in.readObject();
    }

    Object stream(InputStream in) throws Exception {
        return new ObjectInputStream(in).readObject();
    }

    Object unshared(ObjectInputStream in) throws Exception {
        in.readUnshared();
        return in.readObject();
    }

    void twice(ObjectInputStream in) throws Exception {
        in.readObject();
        in.readObject();
    }

    Object bytes(byte[] data) throws Exception {
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(data))) {
            return in.readObject();
        }
    }

    Object input(ObjectInput in) throws Exception {
        return in.readObject();
    }

    Object chained(InputStream in) throws Exception {
        return new ObjectInputStream(in)
            .readObject();
    }

    Object sub(Own in) throws Exception {
        return in.readObject();
    }

    Supplier<Object> lambda(ObjectInputStream in) {
        return () -> {
            try {
                return in.readObject();
            } catch (Exception e) {
                return null;
            }
        };
    }

    Callable<Object> anonymous(ObjectInputStream in) {
        return new Callable<Object>() {
            public Object call() throws Exception {
                return in.readObject();
            }
        };
    }

    Object reference(ObjectInputStream in) throws Exception {
        Callable<Object> read = in::readObject;
        return read.call();
    }

    // Not deserialization: primitives, the default fields of a serializable class, and XMLDecoder.
    Object others(ObjectInputStream in, XMLDecoder decoder) throws Exception {
        in.readInt();
        in.readUTF();
        in.defaultReadObject();
        return decoder.readObject();
    }

    static class Own extends ObjectInputStream {
        Own(InputStream in) throws IOException {
            super(in);
        }
    }

    enum Kind {
        ONE;
        Object read(ObjectInputStream in) throws Exception {
            return in.readObject();
        }
    }

    interface Reader {
        default Object read(ObjectInputStream in) throws Exception {
            return in.readUnshared();
        }
    }
}
