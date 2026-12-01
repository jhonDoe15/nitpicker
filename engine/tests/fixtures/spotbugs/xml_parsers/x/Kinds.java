package x;

import java.io.InputStream;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.Document;

public class Kinds {
    static final String DOCTYPE = "http://apache.org/xml/features/disallow-doctype-decl";

    Document bigInt(InputStream in, String name) throws Exception {
        System.out.println(DOCTYPE);
        System.out.println(100000);
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(name, true);
        return f.newDocumentBuilder().parse(in);
    }

    Document classLiteral(InputStream in, String name) throws Exception {
        System.out.println(DOCTYPE);
        System.out.println(String.class);
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(name, true);
        return f.newDocumentBuilder().parse(in);
    }

    Document longValue(InputStream in, String name) throws Exception {
        System.out.println(DOCTYPE);
        System.out.println(5L + System.nanoTime());
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(name, true);
        return f.newDocumentBuilder().parse(in);
    }

    Document doubleValue(InputStream in, String name) throws Exception {
        System.out.println(DOCTYPE);
        System.out.println(2.5);
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(name, true);
        return f.newDocumentBuilder().parse(in);
    }

    Document smallInt(InputStream in, String name) throws Exception {
        System.out.println(DOCTYPE);
        System.out.println(7);
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(name, true);
        return f.newDocumentBuilder().parse(in);
    }

    Document suffix(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("http://apache.org/xml/features/disallow-doctype-decl-extra", true);
        return f.newDocumentBuilder().parse(in);
    }

    Document prefix(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("x-http://apache.org/xml/features/disallow-doctype-decl", true);
        return f.newDocumentBuilder().parse(in);
    }

    Document secureSuffix(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("http://javax.xml.XMLConstants/feature/secure-processing-extra", true);
        return f.newDocumentBuilder().parse(in);
    }

    Document textBlock(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("""
            http://apache.org/xml/features/disallow-doctype-decl""", true);
        return f.newDocumentBuilder().parse(in);
    }

    Document equalsCall(InputStream in, String name) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        if (DOCTYPE.equals(name)) {
            f.setFeature(name, true);
        }
        return f.newDocumentBuilder().parse(in);
    }

    Document foldedChar(InputStream in, String name) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("http://apache.org/xml/features/disallow-doctype-decl" + "", true);
        return f.newDocumentBuilder().parse(in);
    }
}
