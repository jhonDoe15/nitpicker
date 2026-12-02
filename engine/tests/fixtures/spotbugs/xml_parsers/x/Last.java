package x;

import java.io.InputStream;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.Document;

public class Last {
    static final String DOCTYPE = "http://apache.org/xml/features/disallow-doctype-decl";

    Document before(InputStream in, String name) throws Exception {
        System.out.println(DOCTYPE);
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(name, true);
        return f.newDocumentBuilder().parse(in);
    }

    Document between(InputStream in, String name) throws Exception {
        System.out.println(DOCTYPE);
        System.out.println("other");
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(name, true);
        return f.newDocumentBuilder().parse(in);
    }

    Document afterOther(InputStream in, String name) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(name, true);
        System.out.println(DOCTYPE);
        System.out.println("other");
        f.setFeature(name, true);
        return f.newDocumentBuilder().parse(in);
    }

    Document sameCall(InputStream in, String name) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(name == null ? DOCTYPE : name, true);
        return f.newDocumentBuilder().parse(in);
    }

    Document valueLast(InputStream in, String name) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(name, DOCTYPE.isEmpty());
        return f.newDocumentBuilder().parse(in);
    }

    Document otherNamed(InputStream in, String name) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("http://xml.org/sax/features/external-general-entities", false);
        f.setFeature(name, true);
        return f.newDocumentBuilder().parse(in);
    }
}
