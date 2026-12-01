import type { Placed } from '../spotbugs-placed.mts';

const WARNING = 'warning';
const LEVELS = { 1: WARNING, 2: WARNING };

export const XML_PATTERNS: readonly string[] = [
  'XXE_DOCUMENT',
  'XXE_SAXPARSER',
  'XXE_XMLREADER',
  'XXE_XPATH',
  'XXE_XMLSTREAMREADER',
  'XML_DECODER',
];

export const XML_PLACED: Readonly<Record<string, Placed>> = {
  XXE_DOCUMENT: { text: 'XML parsing vulnerable to XXE (DocumentBuilder)', levels: LEVELS },
  XXE_SAXPARSER: { text: 'XML parsing vulnerable to XXE (SAXParser)', levels: LEVELS },
  XXE_XMLREADER: { text: 'XML parsing vulnerable to XXE (XMLReader)', levels: LEVELS },
  XXE_XPATH: { text: 'XML parsing vulnerable to XXE (XPathExpression)', levels: LEVELS },
  XXE_XMLSTREAMREADER: { text: 'XML parsing vulnerable to XXE (XMLStreamReader)', levels: LEVELS },
  XML_DECODER: { text: 'XMLDecoder usage', levels: LEVELS },
};
