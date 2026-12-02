package x;

import java.io.InputStream;
import javax.xml.parsers.DocumentBuilderFactory;
import org.xml.sax.DTDHandler;
import org.xml.sax.EntityResolver;
import org.xml.sax.InputSource;
import org.xml.sax.XMLReader;
import org.xml.sax.helpers.XMLFilterImpl;
import org.xml.sax.helpers.XMLReaderFactory;

public class Owners {
    static class Own {
        void setEntityResolver(EntityResolver r) {
        }
    }

    interface Wider extends XMLReader {
    }

    void filter(InputSource in, EntityResolver h, XMLFilterImpl f) throws Exception {
        f.setEntityResolver(h);
        XMLReaderFactory.createXMLReader().parse(in);
    }

    void own(InputSource in, EntityResolver h) throws Exception {
        new Own().setEntityResolver(h);
        XMLReaderFactory.createXMLReader().parse(in);
    }

    void wider(InputSource in, EntityResolver h, Wider w) throws Exception {
        w.setEntityResolver(h);
        XMLReaderFactory.createXMLReader().parse(in);
    }

    void dtd(InputSource in, DTDHandler h) throws Exception {
        XMLReader r = XMLReaderFactory.createXMLReader();
        r.setDTDHandler(h);
        r.parse(in);
    }

    void lambdaResolver(InputSource in) throws Exception {
        XMLReader r = XMLReaderFactory.createXMLReader();
        Runnable x = () -> {
            try {
                r.setEntityResolver(null);
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
        };
        r.parse(in);
    }

    void resolverThenDocument(InputStream in, EntityResolver h, XMLReader r) throws Exception {
        r.setEntityResolver(h);
        DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in);
    }

    void resolverInstance(InputStream in, EntityResolver h) throws Exception {
        XMLReader r = XMLReaderFactory.createXMLReader();
        r.setEntityResolver(h);
        DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(in);
    }
}
