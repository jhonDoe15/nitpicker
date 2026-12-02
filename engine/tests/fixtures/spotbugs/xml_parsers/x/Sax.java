package x;

import java.io.File;
import java.io.InputStream;
import javax.xml.XMLConstants;
import javax.xml.parsers.SAXParser;
import javax.xml.parsers.SAXParserFactory;
import org.xml.sax.HandlerBase;
import org.xml.sax.InputSource;
import org.xml.sax.XMLReader;
import org.xml.sax.helpers.DefaultHandler;
import org.xml.sax.helpers.XMLFilterImpl;
import org.xml.sax.helpers.XMLReaderFactory;

public class Sax {
    static final String DOCTYPE = "http://apache.org/xml/features/disallow-doctype-decl";

    void parserStream(InputStream in, DefaultHandler h) throws Exception {
        SAXParserFactory.newInstance().newSAXParser().parse(in, h);
    }

    void parserFile(File in, DefaultHandler h) throws Exception {
        SAXParserFactory.newInstance().newSAXParser().parse(in, h);
    }

    void parserUri(String in, DefaultHandler h) throws Exception {
        SAXParserFactory.newInstance().newSAXParser().parse(in, h);
    }

    void parserSource(InputSource in, DefaultHandler h) throws Exception {
        SAXParserFactory.newInstance().newSAXParser().parse(in, h);
    }

    void parserId(InputStream in, DefaultHandler h) throws Exception {
        SAXParserFactory.newInstance().newSAXParser().parse(in, h, "id");
    }

    void parserOld(InputStream in, HandlerBase h) throws Exception {
        SAXParserFactory.newInstance().newSAXParser().parse(in, h);
    }

    void parserDefault(InputStream in, DefaultHandler h) throws Exception {
        SAXParserFactory.newDefaultInstance().newSAXParser().parse(in, h);
    }

    void parserParameter(SAXParser p, InputStream in, DefaultHandler h) throws Exception {
        p.parse(in, h);
    }

    void parserDoctype(InputStream in, DefaultHandler h) throws Exception {
        SAXParserFactory f = SAXParserFactory.newInstance();
        f.setFeature(DOCTYPE, true);
        f.newSAXParser().parse(in, h);
    }

    void parserSecure(InputStream in, DefaultHandler h) throws Exception {
        SAXParserFactory f = SAXParserFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        f.newSAXParser().parse(in, h);
    }

    void parserGeneral(InputStream in, DefaultHandler h) throws Exception {
        SAXParserFactory f = SAXParserFactory.newInstance();
        f.setFeature("http://xml.org/sax/features/external-general-entities", false);
        f.newSAXParser().parse(in, h);
    }

    void parserProperty(InputStream in, DefaultHandler h) throws Exception {
        SAXParser p = SAXParserFactory.newInstance().newSAXParser();
        p.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        p.parse(in, h);
    }

    void parserReaderFeature(InputStream in, DefaultHandler h) throws Exception {
        SAXParser p = SAXParserFactory.newInstance().newSAXParser();
        p.getXMLReader().setFeature(DOCTYPE, true);
        p.parse(in, h);
    }

    void parserTwice(InputStream in, DefaultHandler h) throws Exception {
        SAXParser p = SAXParserFactory.newInstance().newSAXParser();
        p.parse(in, h);
        p.parse(in, h);
    }

    void readerOfParser(InputSource in) throws Exception {
        SAXParserFactory.newInstance().newSAXParser().getXMLReader().parse(in);
    }

    void readerOfParserDoctype(InputSource in) throws Exception {
        XMLReader r = SAXParserFactory.newInstance().newSAXParser().getXMLReader();
        r.setFeature(DOCTYPE, true);
        r.parse(in);
    }

    void readerCreated(InputSource in) throws Exception {
        XMLReaderFactory.createXMLReader().parse(in);
    }

    void readerUri(String in) throws Exception {
        XMLReaderFactory.createXMLReader().parse(in);
    }

    void readerNamed(InputSource in) throws Exception {
        XMLReaderFactory.createXMLReader("org.apache.xerces.parsers.SAXParser").parse(in);
    }

    void readerParameter(XMLReader r, InputSource in) throws Exception {
        r.parse(in);
    }

    void readerDoctype(InputSource in) throws Exception {
        XMLReader r = XMLReaderFactory.createXMLReader();
        r.setFeature(DOCTYPE, true);
        r.parse(in);
    }

    void readerSecure(InputSource in) throws Exception {
        XMLReader r = XMLReaderFactory.createXMLReader();
        r.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        r.parse(in);
    }

    void readerGeneral(InputSource in) throws Exception {
        XMLReader r = XMLReaderFactory.createXMLReader();
        r.setFeature("http://xml.org/sax/features/external-general-entities", false);
        r.setFeature("http://xml.org/sax/features/external-parameter-entities", false);
        r.parse(in);
    }

    void readerProperty(InputSource in) throws Exception {
        XMLReader r = XMLReaderFactory.createXMLReader();
        r.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        r.parse(in);
    }

    void readerHandlers(InputSource in, DefaultHandler h) throws Exception {
        XMLReader r = XMLReaderFactory.createXMLReader();
        r.setContentHandler(h);
        r.setEntityResolver(h);
        r.parse(in);
    }

    void readerFilter(XMLFilterImpl f, InputSource in) throws Exception {
        f.parse(in);
    }

    void readerTwice(InputSource in, InputSource other) throws Exception {
        XMLReader r = XMLReaderFactory.createXMLReader();
        r.parse(in);
        r.parse(other);
    }

    void readerAndParser(InputSource in, DefaultHandler h) throws Exception {
        SAXParserFactory.newInstance().newSAXParser().parse(in, h);
        XMLReaderFactory.createXMLReader().parse(in);
    }

    void readerAndParserDoctype(InputSource in, DefaultHandler h) throws Exception {
        SAXParserFactory f = SAXParserFactory.newInstance();
        f.setFeature(DOCTYPE, true);
        f.newSAXParser().parse(in, h);
        XMLReaderFactory.createXMLReader().parse(in);
    }

    void readerAndDocument(InputSource in) throws Exception {
        javax.xml.parsers.DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in);
        XMLReaderFactory.createXMLReader().parse(in);
    }

    Runnable lambda(InputSource in) {
        return () -> {
            try {
                XMLReaderFactory.createXMLReader().parse(in);
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
        };
    }
}
