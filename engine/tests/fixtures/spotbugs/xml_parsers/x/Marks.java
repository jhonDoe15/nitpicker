package x;

import java.io.InputStream;
import javax.xml.parsers.DocumentBuilder;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.transform.TransformerFactory;
import org.w3c.dom.Document;
import org.xml.sax.InputSource;

public class Marks {
    static final String DOCTYPE = "http://apache.org/xml/features/disallow-doctype-decl";

    static class Single {
        void setFeature(String name) {
        }
    }

    static class Plain extends DocumentBuilder {
        public Document parse(InputSource in) {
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

    Document markOnly(InputStream in) throws Exception {
        String shown = "http://apache.org/xml/features/disallow-doctype-decl";
        System.out.println(shown.length());
        return DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in);
    }

    Document unknownSetter(InputStream in, String name) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(name, true);
        System.out.println(DOCTYPE);
        return f.newDocumentBuilder().parse(in);
    }

    Document singleSetter(InputStream in) throws Exception {
        new Single().setFeature(DOCTYPE);
        return DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in);
    }

    Document inherited(Plain p, InputStream in) throws Exception {
        return p.parse(in);
    }

    Document transformer(InputStream in) throws Exception {
        TransformerFactory t = TransformerFactory.newInstance();
        t.setFeature("http://javax.xml.XMLConstants/feature/secure-processing", true);
        return DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in);
    }

    Document runtimeJoin(InputStream in, String part) throws Exception {
        String head = "http://apache.org/xml/features/";
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(head + "disallow-doctype-decl", true);
        return f.newDocumentBuilder().parse(in);
    }

    Document inLambda(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        Runnable r = () -> {
            try {
                f.setFeature(DOCTYPE, true);
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
        };
        r.run();
        return f.newDocumentBuilder().parse(in);
    }

    Document inAnonymous(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        Runnable r = new Runnable() {
            public void run() {
                try {
                    f.setFeature(DOCTYPE, true);
                } catch (Exception e) {
                    throw new IllegalStateException(e);
                }
            }
        };
        r.run();
        return f.newDocumentBuilder().parse(in);
    }

    Document reused(InputStream in, InputStream other) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        DocumentBuilder first = f.newDocumentBuilder();
        first.parse(in);
        f.setFeature(DOCTYPE, true);
        return f.newDocumentBuilder().parse(other);
    }
}
