package x;

import java.io.InputStream;
import javax.xml.stream.XMLInputFactory;
import javax.xml.stream.XMLStreamReader;

public class Flags {
    static final boolean OFF = false;
    static boolean loose = false;

    XMLStreamReader boxedConstant(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, Boolean.FALSE);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader boxedValue(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, Boolean.valueOf(false));
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader localOff(InputStream in) throws Exception {
        boolean off = false;
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, off);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader finalLocalOff(InputStream in) throws Exception {
        final boolean off = false;
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, off);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader constantOff(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, OFF);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader looseOff(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, loose);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader negated(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, !true);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader ternaryOff(InputStream in, boolean x) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, x ? false : false);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader ternaryMixed(InputStream in, boolean x) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, x ? false : true);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader stringFalse(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, "false");
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader intZero(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, 0);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader nullValue(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, null);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader localName(InputStream in) throws Exception {
        String name = "javax.xml.stream.supportDTD";
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(name, false);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader nameThenDifferentValue(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, true);
        f.setProperty(XMLInputFactory.SUPPORT_DTD, false);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader falseThenTrue(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, false);
        f.setProperty(XMLInputFactory.SUPPORT_DTD, true);
        return f.createXMLStreamReader(in);
    }

    XMLStreamReader otherSetter(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        javax.xml.parsers.DocumentBuilderFactory g = javax.xml.parsers.DocumentBuilderFactory.newInstance();
        g.setAttribute("javax.xml.stream.supportDTD", false);
        return f.createXMLStreamReader(in);
    }

    static class Setter {
        void setProperty(String name, Object value) {
        }
    }

    XMLStreamReader customSetter(InputStream in) throws Exception {
        new Setter().setProperty(XMLInputFactory.SUPPORT_DTD, false);
        return XMLInputFactory.newInstance().createXMLStreamReader(in);
    }

    XMLStreamReader dtdHandlerFlag(InputStream in) throws Exception {
        XMLInputFactory f = XMLInputFactory.newInstance();
        f.setProperty(XMLInputFactory.SUPPORT_DTD, false);
        XMLInputFactory g = XMLInputFactory.newFactory();
        return g.createXMLStreamReader(in);
    }
}
