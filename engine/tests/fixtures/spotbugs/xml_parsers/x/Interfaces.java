package x;

import org.xml.sax.EntityResolver;
import org.xml.sax.InputSource;
import org.xml.sax.XMLFilter;
import org.xml.sax.XMLReader;
import org.xml.sax.helpers.XMLReaderFactory;

public class Interfaces {
    interface Hook {
        void setEntityResolver(EntityResolver r);
    }

    interface Odd {
        void setEntityResolver(String r);
    }

    interface Wide {
        void setEntityResolver(EntityResolver r, int extra);
    }

    void hook(InputSource in, EntityResolver h, Hook k) throws Exception {
        k.setEntityResolver(h);
        XMLReaderFactory.createXMLReader().parse(in);
    }

    void odd(InputSource in, Odd k) throws Exception {
        k.setEntityResolver("x");
        XMLReaderFactory.createXMLReader().parse(in);
    }

    void wide(InputSource in, EntityResolver h, Wide k) throws Exception {
        k.setEntityResolver(h, 1);
        XMLReaderFactory.createXMLReader().parse(in);
    }

    void filter(InputSource in, EntityResolver h, XMLFilter k) throws Exception {
        k.setEntityResolver(h);
        XMLReaderFactory.createXMLReader().parse(in);
    }

    void reader(InputSource in, EntityResolver h, XMLReader k) throws Exception {
        k.setEntityResolver(h);
        XMLReaderFactory.createXMLReader().parse(in);
    }
}
