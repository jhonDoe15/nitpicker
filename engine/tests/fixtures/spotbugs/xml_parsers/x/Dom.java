package x;

import java.io.File;
import java.io.InputStream;
import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilder;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.Document;
import org.xml.sax.EntityResolver;
import org.xml.sax.InputSource;

public class Dom {
    private DocumentBuilderFactory kept = DocumentBuilderFactory.newInstance();

    Document plain(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        DocumentBuilder b = f.newDocumentBuilder();
        return b.parse(in);
    }

    Document chained(InputStream in) throws Exception {
        return DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in);
    }

    Document file(File in) throws Exception {
        return DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in);
    }

    Document uri(String in) throws Exception {
        return DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in);
    }

    Document source(InputSource in) throws Exception {
        return DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in);
    }

    Document withId(InputStream in) throws Exception {
        return DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in, "id");
    }

    Document twice(InputStream in, InputStream other) throws Exception {
        DocumentBuilder b = DocumentBuilderFactory.newInstance().newDocumentBuilder();
        b.parse(in);
        return b.parse(other);
    }

    Document noParse() throws Exception {
        DocumentBuilder b = DocumentBuilderFactory.newInstance().newDocumentBuilder();
        return b.newDocument();
    }

    Document doctype(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        return f.newDocumentBuilder().parse(in);
    }

    Document doctypeFalse(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", false);
        return f.newDocumentBuilder().parse(in);
    }

    Document secure(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        return f.newDocumentBuilder().parse(in);
    }

    Document secureFalse(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, false);
        return f.newDocumentBuilder().parse(in);
    }

    Document general(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("http://xml.org/sax/features/external-general-entities", false);
        return f.newDocumentBuilder().parse(in);
    }

    Document generalAndParameter(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("http://xml.org/sax/features/external-general-entities", false);
        f.setFeature("http://xml.org/sax/features/external-parameter-entities", false);
        return f.newDocumentBuilder().parse(in);
    }

    Document parameter(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("http://xml.org/sax/features/external-parameter-entities", false);
        return f.newDocumentBuilder().parse(in);
    }

    Document external(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("http://apache.org/xml/features/nonvalidating/load-external-dtd", false);
        return f.newDocumentBuilder().parse(in);
    }

    Document include(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setXIncludeAware(false);
        return f.newDocumentBuilder().parse(in);
    }

    Document expand(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setExpandEntityReferences(false);
        return f.newDocumentBuilder().parse(in);
    }

    Document access(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        return f.newDocumentBuilder().parse(in);
    }

    Document accessBoth(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        return f.newDocumentBuilder().parse(in);
    }

    Document otherFactory(InputStream in) throws Exception {
        DocumentBuilderFactory g = DocumentBuilderFactory.newInstance();
        g.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        return f.newDocumentBuilder().parse(in);
    }

    Document afterParse(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        Document d = f.newDocumentBuilder().parse(in);
        f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        return d;
    }

    Document unknownValue(InputStream in, boolean on) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", on);
        return f.newDocumentBuilder().parse(in);
    }

    Document unknownName(InputStream in, String name) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(name, true);
        return f.newDocumentBuilder().parse(in);
    }

    Document localName(InputStream in) throws Exception {
        String name = "http://apache.org/xml/features/disallow-doctype-decl";
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature(name, true);
        return f.newDocumentBuilder().parse(in);
    }

    Document localValue(InputStream in) throws Exception {
        boolean on = true;
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", on);
        return f.newDocumentBuilder().parse(in);
    }

    Document finalValue(InputStream in) throws Exception {
        final boolean on = true;
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", on);
        return f.newDocumentBuilder().parse(in);
    }

    Document factoryParameter(DocumentBuilderFactory f, InputStream in) throws Exception {
        return f.newDocumentBuilder().parse(in);
    }

    Document builderParameter(DocumentBuilder b, InputStream in) throws Exception {
        return b.parse(in);
    }

    Document factoryField(InputStream in) throws Exception {
        return kept.newDocumentBuilder().parse(in);
    }

    Document factoryFieldSet(InputStream in) throws Exception {
        kept.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        return kept.newDocumentBuilder().parse(in);
    }

    Document resolver(InputStream in) throws Exception {
        DocumentBuilder b = DocumentBuilderFactory.newInstance().newDocumentBuilder();
        b.setEntityResolver((id, system) -> null);
        return b.parse(in);
    }

    Document namespaceAware(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setNamespaceAware(true);
        f.setValidating(false);
        return f.newDocumentBuilder().parse(in);
    }

    Runnable lambda(InputStream in) {
        return () -> {
            try {
                DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in);
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
        };
    }

    Runnable lambdaSet(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        return () -> {
            try {
                f.newDocumentBuilder().parse(in);
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
        };
    }

    Runnable lambdaSetInside(InputStream in) {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        return () -> {
            try {
                f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
                f.newDocumentBuilder().parse(in);
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
        };
    }

    Object anonymous(InputStream in) {
        return new Object() {
            @Override
            public String toString() {
                try {
                    return String.valueOf(DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in));
                } catch (Exception e) {
                    throw new IllegalStateException(e);
                }
            }
        };
    }

    Document sameLine(InputStream in, InputStream other) throws Exception {
        DocumentBuilder b = DocumentBuilderFactory.newInstance().newDocumentBuilder();
        return b.parse(in) == null ? null : b.parse(other);
    }

    Document trySet(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        try {
            f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        } catch (Exception e) {
            return null;
        }
        return f.newDocumentBuilder().parse(in);
    }

    Document branchSet(InputStream in, boolean strict) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        if (strict) {
            f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        }
        return f.newDocumentBuilder().parse(in);
    }

    Document builderFromBuilder(InputStream in) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        DocumentBuilder b = f.newDocumentBuilder();
        f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        return b.parse(in);
    }
}
