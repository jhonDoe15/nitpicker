package x;

import java.io.InputStream;
import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilder;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.parsers.SAXParserFactory;
import org.w3c.dom.Document;
import org.xml.sax.XMLReader;
import org.xml.sax.helpers.XMLReaderFactory;

public class Gate {
    static final String DOCTYPE = "http://apache.org/xml/features/disallow-doctype-decl";
    static String loose = "http://apache.org/xml/features/disallow-doctype-decl";
    private final String own = "http://apache.org/xml/features/disallow-doctype-decl";

    static class Settings {
        void setFeature(String name, boolean value) {
        }
    }

    static class Mine extends DocumentBuilder {
        public Document parse(org.xml.sax.InputSource in) {
            return null;
        }
        public boolean isNamespaceAware() {
            return false;
        }
        public boolean isValidating() {
            return false;
        }
        public void setEntityResolver(org.xml.sax.EntityResolver er) {
        }
        public void setErrorHandler(org.xml.sax.ErrorHandler eh) {
        }
        public Document newDocument() {
            return null;
        }
        public org.w3c.dom.DOMImplementation getDOMImplementation() {
            return null;
        }
    }

    Document literalSecure(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("http://javax.xml.XMLConstants/feature/secure-processing", true);
        return f.newDocumentBuilder().parse(in);
    }

    Document shortName(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("disallow-doctype-decl", true);
        return f.newDocumentBuilder().parse(in);
    }

    Document otherHost(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("http://example.com/xml/features/disallow-doctype-decl", true);
        return f.newDocumentBuilder().parse(in);
    }

    Document upper(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("HTTP://APACHE.ORG/XML/FEATURES/DISALLOW-DOCTYPE-DECL", true);
        return f.newDocumentBuilder().parse(in);
    }

    Document general(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("http://xml.org/sax/features/external-general-entities", true);
        return f.newDocumentBuilder().parse(in);
    }

    Document joined(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("http://apache.org/xml/features/" + "disallow-doctype-decl", true);
        return f.newDocumentBuilder().parse(in);
    }

    Document staticFinal(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(DOCTYPE, true);
        return f.newDocumentBuilder().parse(in);
    }

    Document staticLoose(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(loose, true);
        return f.newDocumentBuilder().parse(in);
    }

    Document instanceFinal(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(own, true);
        return f.newDocumentBuilder().parse(in);
    }

    Document ternary(InputStream in, boolean on) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(on ? DOCTYPE : DOCTYPE, true);
        return f.newDocumentBuilder().parse(in);
    }

    Document viaCall(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(DOCTYPE.trim(), true);
        return f.newDocumentBuilder().parse(in);
    }

    Document customSetter(InputStream in) throws Exception {
        Settings s = new Settings();
        s.setFeature(DOCTYPE, true);
        return DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in);
    }

    Document saxSetter(InputStream in) throws Exception {
        SAXParserFactory s = SAXParserFactory.newInstance();
        s.setFeature(DOCTYPE, true);
        return DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in);
    }

    Document readerSetter(InputStream in) throws Exception {
        XMLReader r = XMLReaderFactory.createXMLReader();
        r.setFeature(DOCTYPE, true);
        return DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in);
    }

    void helper(DocumentBuilderFactory f) throws Exception {
        f.setFeature(DOCTYPE, true);
    }

    Document helped(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        helper(f);
        return f.newDocumentBuilder().parse(in);
    }

    Document attribute(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setAttribute(DOCTYPE, true);
        return f.newDocumentBuilder().parse(in);
    }

    Document secureAttribute(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setAttribute(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        return f.newDocumentBuilder().parse(in);
    }

    Document twoBuilders(InputStream in, InputStream other) throws Exception {
        DocumentBuilderFactory g = DocumentBuilderFactory.newInstance();
        g.setFeature(DOCTYPE, true);
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.newDocumentBuilder().parse(in);
        return g.newDocumentBuilder().parse(other);
    }

    Document defaultInstance(InputStream in) throws Exception {
        return DocumentBuilderFactory.newDefaultInstance().newDocumentBuilder().parse(in);
    }

    Document nsInstance(InputStream in) throws Exception {
        return DocumentBuilderFactory.newNSInstance().newDocumentBuilder().parse(in);
    }

    Document own(InputStream in) throws Exception {
        return new Mine().parse(new org.xml.sax.InputSource(in));
    }

    Document viaOwnType(Mine in, InputStream data) throws Exception {
        return in.parse(data);
    }

    DocumentBuilder made() throws Exception {
        return DocumentBuilderFactory.newInstance().newDocumentBuilder();
    }

    Document fromHelper(InputStream in) throws Exception {
        return made().parse(in);
    }

    Document tryFinally(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        try {
            return f.newDocumentBuilder().parse(in);
        } finally {
            f.setFeature(DOCTYPE, true);
        }
    }

    static final Document ONCE;

    static {
        Document d = null;
        try {
            d = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse("file");
        } catch (Exception e) {
            d = null;
        }
        ONCE = d;
    }

    final Document each = parseEach();

    Document parseEach() {
        try {
            return DocumentBuilderFactory.newInstance().newDocumentBuilder().parse("file");
        } catch (Exception e) {
            return null;
        }
    }

    Gate() throws Exception {
        DocumentBuilderFactory.newInstance().newDocumentBuilder().parse("file");
    }

    {
        try {
            DocumentBuilderFactory.newInstance().newDocumentBuilder().parse("file");
        } catch (Exception e) {
            throw new IllegalStateException(e);
        }
    }
}
