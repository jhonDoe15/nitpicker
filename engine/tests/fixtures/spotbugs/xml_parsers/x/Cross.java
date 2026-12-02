package x;

import java.beans.XMLDecoder;
import java.io.InputStream;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.stream.XMLInputFactory;
import javax.xml.xpath.XPathExpression;
import javax.xml.xpath.XPathFactory;
import org.xml.sax.EntityResolver;
import org.xml.sax.InputSource;
import org.xml.sax.XMLReader;
import org.xml.sax.helpers.XMLReaderFactory;

public class Cross {
    Object streamWithDocumentSet(InputStream in) throws Exception {
        DocumentBuilderFactory.newInstance().setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        return XMLInputFactory.newInstance().createXMLStreamReader(in);
    }

    Object documentWithStreamSet(InputStream in) throws Exception {
        XMLInputFactory.newInstance().setProperty(XMLInputFactory.SUPPORT_DTD, false);
        return DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in);
    }

    Object pathWithResolver(InputSource in, EntityResolver h, XMLReader r) throws Exception {
        r.setEntityResolver(h);
        XPathExpression e = XPathFactory.newInstance().newXPath().compile("/a");
        return e.evaluate(in);
    }

    Object streamWithResolver(InputStream in, EntityResolver h, XMLReader r) throws Exception {
        r.setEntityResolver(h);
        return XMLInputFactory.newInstance().createXMLStreamReader(in);
    }

    Object readerWithStreamSet(InputSource in) throws Exception {
        XMLInputFactory.newInstance().setProperty(XMLInputFactory.SUPPORT_DTD, false);
        XMLReaderFactory.createXMLReader().parse(in);
        return null;
    }

    Object decoderWithSets(InputStream in, XMLReader r, EntityResolver h) throws Exception {
        DocumentBuilderFactory.newInstance().setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        r.setEntityResolver(h);
        XMLInputFactory.newInstance().setProperty(XMLInputFactory.SUPPORT_DTD, false);
        return new XMLDecoder(in);
    }

    Object pathWithStreamSet(InputSource in) throws Exception {
        XMLInputFactory.newInstance().setProperty(XMLInputFactory.SUPPORT_DTD, false);
        XPathExpression e = XPathFactory.newInstance().newXPath().compile("/a");
        return e.evaluate(in);
    }

    Object all(InputStream in, InputSource src) throws Exception {
        DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in);
        XMLInputFactory.newInstance().createXMLStreamReader(in);
        XMLReaderFactory.createXMLReader().parse(src);
        XPathFactory.newInstance().newXPath().compile("/a").evaluate(src);
        return new XMLDecoder(in);
    }
}
