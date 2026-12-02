package x;

import java.io.InputStream;
import java.io.Reader;
import javax.xml.stream.EventFilter;
import javax.xml.stream.XMLEventReader;
import javax.xml.stream.XMLInputFactory;
import javax.xml.stream.XMLStreamReader;
import javax.xml.transform.Source;
import org.xml.sax.InputSource;
import org.xml.sax.XMLFilter;
import org.xml.sax.XMLReader;

public class Extra {
    interface Wider extends XMLReader {
    }

    Object eventReader(Reader in) throws Exception {
        return XMLInputFactory.newInstance().createXMLEventReader(in);
    }

    Object eventSource(Source in) throws Exception {
        return XMLInputFactory.newInstance().createXMLEventReader(in);
    }

    Object eventStream(XMLStreamReader in) throws Exception {
        return XMLInputFactory.newInstance().createXMLEventReader(in);
    }

    Object eventIdReader(String id, Reader in) throws Exception {
        return XMLInputFactory.newInstance().createXMLEventReader(id, in);
    }

    Object eventIdStream(String id, InputStream in) throws Exception {
        return XMLInputFactory.newInstance().createXMLEventReader(id, in);
    }

    Object eventEncoded(InputStream in) throws Exception {
        return XMLInputFactory.newInstance().createXMLEventReader(in, "UTF-8");
    }

    Object filteredEvents(XMLEventReader in, EventFilter f) throws Exception {
        return XMLInputFactory.newInstance().createFilteredReader(in, f);
    }

    void filterInterface(XMLFilter f, InputSource in) throws Exception {
        f.parse(in);
    }

    void widerInterface(Wider f, InputSource in) throws Exception {
        f.parse(in);
    }

    void widerUri(Wider f, String in) throws Exception {
        f.parse(in);
    }
}
