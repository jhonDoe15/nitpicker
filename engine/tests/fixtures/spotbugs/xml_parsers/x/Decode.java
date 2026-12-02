package x;

import java.beans.ExceptionListener;
import java.beans.XMLDecoder;
import java.io.InputStream;
import javax.xml.XMLConstants;
import javax.xml.xpath.XPathExpression;
import javax.xml.xpath.XPathFactory;
import org.xml.sax.InputSource;

public class Decode {
    static class Mine extends XMLDecoder {
        Mine(InputStream in) {
            super(in);
        }

        Mine(InputStream in, Object owner) {
            super(in, owner);
        }

        Mine() {
            super((InputStream) null);
        }
    }

    static class Deeper extends Mine {
        Deeper(InputStream in) {
            super(in);
        }
    }

    Object one(InputStream in) {
        XMLDecoder d = new XMLDecoder(in);
        return d.readObject();
    }

    Object owner(InputStream in, Object o) {
        return new XMLDecoder(in, o);
    }

    Object listener(InputStream in, Object o, ExceptionListener l) {
        return new XMLDecoder(in, o, l);
    }

    Object loader(InputStream in, Object o, ExceptionListener l, ClassLoader c) {
        return new XMLDecoder(in, o, l, c);
    }

    Object source(org.xml.sax.InputSource in) {
        return new XMLDecoder(in);
    }

    Object twiceOnLine(InputStream in) {
        return new XMLDecoder(in).readObject() == null ? new XMLDecoder(in) : null;
    }

    Object twoLines(InputStream in) {
        XMLDecoder a = new XMLDecoder(in);
        XMLDecoder b = new XMLDecoder(in);
        return a == b ? a : b;
    }

    Object subclass(InputStream in) {
        return new Mine(in);
    }

    Object anonymous(InputStream in) {
        return new XMLDecoder(in) {
            @Override
            public Object readObject() {
                return null;
            }
        };
    }

    Object deeper(InputStream in) {
        return new Deeper(in);
    }

    Object lambda(InputStream in) {
        java.util.function.Supplier<Object> s = () -> new XMLDecoder(in);
        return s.get();
    }

    Object reference(java.util.function.Function<InputStream, XMLDecoder> s) {
        java.util.function.Function<InputStream, XMLDecoder> f = XMLDecoder::new;
        return f;
    }

    Object read(XMLDecoder d) {
        return d.readObject();
    }

    static final XMLDecoder KEPT = new XMLDecoder((InputStream) null);

    final Object field = new XMLDecoder((InputStream) null);

    String doctypeSet(InputSource in) throws Exception {
        XPathFactory f = XPathFactory.newInstance();
        f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        XPathExpression e = f.newXPath().compile("/a");
        return e.evaluate(in);
    }

    String secureSet(InputSource in) throws Exception {
        XPathFactory f = XPathFactory.newInstance();
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        XPathExpression e = f.newXPath().compile("/a");
        return e.evaluate(in);
    }

    String other(InputSource in) throws Exception {
        XPathFactory f = XPathFactory.newInstance();
        f.setFeature("http://xml.org/sax/features/external-general-entities", true);
        XPathExpression e = f.newXPath().compile("/a");
        return e.evaluate(in);
    }

    String documentSet(InputSource in) throws Exception {
        javax.xml.parsers.DocumentBuilderFactory.newInstance().setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        XPathExpression e = XPathFactory.newInstance().newXPath().compile("/a");
        return e.evaluate(in);
    }
}
