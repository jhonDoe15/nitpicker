package x;

import java.beans.XMLDecoder;
import java.io.InputStream;
import javax.xml.parsers.DocumentBuilderFactory;

public class Ctors {
    final Object shared = new XMLDecoder((InputStream) null);

    {
        try {
            DocumentBuilderFactory.newInstance().newDocumentBuilder().parse("file");
        } catch (Exception e) {
            throw new IllegalStateException(e);
        }
    }

    Ctors() {
    }

    Ctors(int n) {
        this();
    }

    Ctors(String s) {
    }
}
