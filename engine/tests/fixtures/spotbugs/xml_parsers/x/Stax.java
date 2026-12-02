package x;

import java.io.InputStream;
import java.io.Reader;
import javax.xml.XMLConstants;
import javax.xml.stream.EventFilter;
import javax.xml.stream.StreamFilter;
import javax.xml.stream.XMLInputFactory;
import javax.xml.stream.XMLStreamReader;
import javax.xml.transform.Source;

public class Stax {
    static final String DTD = "javax.xml.stream.supportDTD";

    XMLStreamReader plain(InputStream in) throws Exception {
        return XMLInputFactory.newInstance().createXMLStreamReader(in);
    }

    XMLStreamReader factory(InputStream in) throws Exception {
        return XMLInputFactory.newFactory().createXMLStreamReader(in);
    }

    XMLStreamReader defaults(InputStream in) throws Exception {
        return XMLInputFactory.newDefaultFactory().createXMLStreamReader(in);
    }

    XMLStreamReader reader(Reader in) throws Exception {
        return XMLInputFactory.newInstance().createXMLStreamReader(in);
    }

    XMLStreamReader source(Source in) throws Exception {
        return XMLInputFactory.newInstance().createXMLStreamReader(in);
    }

    XMLStreamReader encoded(InputStream in) throws Exception {
        return XMLInputFactory.newInstance().createXMLStreamReader(in, "UTF-8");
    }

    XMLStreamReader identified(String id, InputStream in) throws Exception {
        return XMLInputFactory.newInstance().createXMLStreamReader(id, in);
    }

    XMLStreamReader identifiedReader(String id, Reader in) throws Exception {
        return XMLInputFactory.newInstance().createXMLStreamReader(id, in);
    }

    Object events(InputStream in) throws Exception {
        return XMLInputFactory.newInstance().createXMLEventReader(in);
    }

    Object filtered(XMLStreamReader in, StreamFilter f) throws Exception {
        return XMLInputFactory.newInstance().createFilteredReader(in, f);
    }

    XMLStreamReader twice(InputStream in, InputStream other) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.createXMLStreamReader(in);
        return f.createXMLStreamReader(other);
    }

    XMLStreamReader parameter(XMLInputFactory f, InputStream in) throws Exception {
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader dtdOff(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, false);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader dtdOn(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, true);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader dtdLiteral(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty("javax.xml.stream.supportDTD", false);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader dtdUnknown(InputStream in, boolean on) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, on);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader entitiesOff(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.IS_SUPPORTING_EXTERNAL_ENTITIES, false);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader entitiesOn(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.IS_SUPPORTING_EXTERNAL_ENTITIES, true);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader replaceOff(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.IS_REPLACING_ENTITY_REFERENCES, false);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader coalesce(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.IS_COALESCING, true);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader accessDtd(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader accessSchema(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader feature(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty("http://apache.org/xml/features/disallow-doctype-decl", true);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader afterwards(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        XMLStreamReader r = f.createXMLStreamReader(in);
        f.setProperty(XMLInputFactory.SUPPORT_DTD, false);
        return r;
    }

    XMLStreamReader otherFactory(InputStream in) throws Exception {
        XMLInputFactory g = XMLInputFactory.newInstance();
        g.setProperty(XMLInputFactory.SUPPORT_DTD, false);
        XMLInputFactory f = XMLInputFactory.newInstance();
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader dtdAfterOther(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, false);
        f.setProperty(XMLInputFactory.IS_COALESCING, true);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader lastNamed(InputStream in, String name) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.IS_COALESCING, true);
        f.setProperty(name, false);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader beforeNamed(InputStream in, String name) throws Exception {
        System.out.println(XMLInputFactory.SUPPORT_DTD);
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(name, false);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader feature2(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader dtdAndLate(InputStream in, String name) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(DTD, false);
        return f.createXMLStreamReader(in);
    }
}
