package x;

import java.beans.XMLDecoder;
import java.io.InputStream;
import javax.xml.namespace.QName;
import javax.xml.parsers.DocumentBuilder;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.stream.XMLInputFactory;
import javax.xml.xpath.XPath;
import javax.xml.xpath.XPathConstants;
import javax.xml.xpath.XPathExpression;
import javax.xml.xpath.XPathFactory;
import org.w3c.dom.Document;
import org.xml.sax.InputSource;

public class Path {
    String sourceText(InputSource in) throws Exception {
        return XPathFactory.newInstance().newXPath().evaluate("/a", in);
    }

    Object sourceTyped(InputSource in) throws Exception {
        return XPathFactory.newInstance().newXPath().evaluate("/a", in, XPathConstants.NODE);
    }

    String documentText(Document in) throws Exception {
        return XPathFactory.newInstance().newXPath().evaluate("/a", in);
    }

    String itemText(Object in) throws Exception {
        return XPathFactory.newInstance().newXPath().evaluate("/a", in);
    }

    String expression(InputSource in) throws Exception {
        XPathExpression e = XPathFactory.newInstance().newXPath().compile("/a");
        return e.evaluate(in);
    }

    Object expressionTyped(InputSource in) throws Exception {
        XPathExpression e = XPathFactory.newInstance().newXPath().compile("/a");
        return e.evaluate(in, XPathConstants.NODE);
    }

    String expressionItem(Document in) throws Exception {
        XPathExpression e = XPathFactory.newInstance().newXPath().compile("/a");
        return e.evaluate(in);
    }

    String parameter(XPath p, InputSource in) throws Exception {
        return p.evaluate("/a", in);
    }

    String doctypeSet(InputSource in) throws Exception {
        XPathFactory f = XPathFactory.newInstance();
        f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        return f.newXPath().evaluate("/a", in);
    }

    String secureSet(InputSource in) throws Exception {
        XPathFactory f = XPathFactory.newInstance();
        f.setFeature(javax.xml.XMLConstants.FEATURE_SECURE_PROCESSING, true);
        return f.newXPath().evaluate("/a", in);
    }

    String twice(InputSource in, InputSource other) throws Exception {
        XPath p = XPathFactory.newInstance().newXPath();
        p.evaluate("/a", in);
        return p.evaluate("/b", other);
    }

    Document documentAndPath(InputStream in) throws Exception {
        DocumentBuilder b = DocumentBuilderFactory.newInstance().newDocumentBuilder();
        Document d = b.parse(in);
        XPathFactory.newInstance().newXPath().evaluate("/a", d);
        return d;
    }

    Object decoder(InputStream in) {
        return new XMLDecoder(in).readObject();
    }
}
