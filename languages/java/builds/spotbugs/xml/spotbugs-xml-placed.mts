import type { Placed } from '../placed/spotbugs-placed-type.mts';

const WARNING = 'warning';
const LEVELS = { 1: WARNING, 2: WARNING };

export const XML_PATTERNS: readonly string[] = [
  'XXE_DOCUMENT',
  'XXE_SAXPARSER',
  'XXE_XMLREADER',
  'XXE_XPATH',
  'XXE_XMLSTREAMREADER',
  'XML_DECODER',
  'XXE_DTD_TRANSFORM_FACTORY',
  'XXE_XSLT_TRANSFORM_FACTORY',
  'XXE_SCHEMA_FACTORY',
  'XXE_VALIDATOR',
];

export const XML_PLACED: Readonly<Record<string, Placed>> = {
  XXE_DOCUMENT: { text: 'XML parsing vulnerable to XXE (DocumentBuilder)', levels: LEVELS },
  XXE_SAXPARSER: { text: 'XML parsing vulnerable to XXE (SAXParser)', levels: LEVELS },
  XXE_XMLREADER: { text: 'XML parsing vulnerable to XXE (XMLReader)', levels: LEVELS },
  XXE_XPATH: { text: 'XML parsing vulnerable to XXE (XPathExpression)', levels: LEVELS },
  XXE_XMLSTREAMREADER: { text: 'XML parsing vulnerable to XXE (XMLStreamReader)', levels: LEVELS },
  XML_DECODER: { text: 'XMLDecoder usage', levels: LEVELS },
  XXE_DTD_TRANSFORM_FACTORY: {
    text: 'XML parsing vulnerable to XXE (TransformerFactory)',
    levels: LEVELS,
  },
  XXE_XSLT_TRANSFORM_FACTORY: {
    text: 'XSLT parsing vulnerable to XXE (TransformerFactory)',
    levels: LEVELS,
  },
  XXE_SCHEMA_FACTORY: { text: 'XML schema processing vulnerable to XXE', levels: LEVELS },
  XXE_VALIDATOR: { text: 'XML validation vulnerable to XXE', levels: LEVELS },
};
