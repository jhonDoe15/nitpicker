package kiln;

import java.io.File;
import java.io.FileReader;
import java.io.FileWriter;
import java.io.IOException;
import java.io.Reader;

public class Readers {
    static int first(File file) throws IOException {
        try (FileReader in = new FileReader(file)) {
            return in.read();
        }
    }

    static void write(File file) throws IOException {
        FileWriter out = new FileWriter(file);
        out.write("x");
        out.close();
    }

    static int kept(File file) throws IOException {
        try (Reader in = new FileReader(file)) {
            return in.read();
        }
    }

    static int inferred(File file) throws IOException {
        try (var in = new FileReader(file)) {
            return in.read();
        }
    }

    static int bare(File file) throws IOException {
        return new FileReader(file).read();
    }
}
