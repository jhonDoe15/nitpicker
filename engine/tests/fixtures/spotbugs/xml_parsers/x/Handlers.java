package x;

import java.io.InputStream;
import javax.xml.parsers.DocumentBuilder;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.parsers.SAXParser;
import javax.xml.parsers.SAXParserFactory;
import org.xml.sax.EntityResolver;
import org.xml.sax.ErrorHandler;
import org.xml.sax.InputSource;
import org.xml.sax.XMLReader;
import org.xml.sax.helpers.DefaultHandler;
import org.xml.sax.helpers.XMLReaderFactory;

public class Handlers {
    void content(InputSource in, DefaultHandler h) throws Exception {
        XMLReader r = XMLReaderFactory.createXMLReader();
        r.setContentHandler(h);
        r.parse(in);
    }

    void resolver(InputSource in, EntityResolver h) throws Exception {
        XMLReader r = XMLReaderFactory.createXMLReader();
        r.setEntityResolver(h);
        r.parse(in);
    }

    void resolverNull(InputSource in) throws Exception {
        XMLReader r = XMLReaderFactory.createXMLReader();
        r.setEntityResolver(null);
        r.parse(in);
    }

    void errors(InputSource in, ErrorHandler h) throws Exception {
        XMLReader r = XMLReaderFactory.createXMLReader();
        r.setErrorHandler(h);
        r.parse(in);
    }

    void resolverAfter(InputSource in, EntityResolver h) throws Exception {
        XMLReader r = XMLReaderFactory.createXMLReader();
        r.parse(in);
        r.setEntityResolver(h);
    }

    void resolverOther(InputSource in, EntityResolver h) throws Exception {
        XMLReader other = XMLReaderFactory.createXMLReader();
        other.setEntityResolver(h);
        XMLReader r = XMLReaderFactory.createXMLReader();
        r.parse(in);
    }

    void resolverDom(InputStream in, EntityResolver h) throws Exception {
        DocumentBuilder b = DocumentBuilderFactory.newInstance().newDocumentBuilder();
        b.setEntityResolver(h);
        b.parse(in);
    }

    void resolverDomLambda(InputStream in) throws Exception {
        DocumentBuilder b = DocumentBuilderFactory.newInstance().newDocumentBuilder();
        b.setEntityResolver((id, system) -> new InputSource());
        b.parse(in);
    }

    void resolverParser(InputStream in, EntityResolver h, DefaultHandler d) throws Exception {
        SAXParser p = SAXParserFactory.newInstance().newSAXParser();
        p.getXMLReader().setEntityResolver(h);
        p.parse(in, d);
    }

    void resolverParserHandler(InputStream in, DefaultHandler d) throws Exception {
        SAXParser p = SAXParserFactory.newInstance().newSAXParser();
        p.parse(in, d);
    }

    void resolverReaderDom(InputSource in, EntityResolver h) throws Exception {
        XMLReaderFactory.createXMLReader().setEntityResolver(h);
        DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in);
    }

    void resolverDomReader(InputSource in, EntityResolver h) throws Exception {
        DocumentBuilderFactory.newInstance().newDocumentBuilder().setEntityResolver(h);
        XMLReaderFactory.createXMLReader().parse(in);
    }
}
