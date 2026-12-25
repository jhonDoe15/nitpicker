//! FindSecBugs' XML parser detectors: XxeDetector (XXE_DOCUMENT, XXE_SAXPARSER, XXE_XMLREADER, XXE_XPATH) and
//! XmlStreamReaderDetector (XXE_XMLSTREAMREADER) in `parsers`, XmlDecoderDetector (XML_DECODER) in `decoder`.
//! TransformerFactoryDetector (XXE_DTD_TRANSFORM_FACTORY, XXE_XSLT_TRANSFORM_FACTORY), SchemaFactoryDetector
//! (XXE_SCHEMA_FACTORY) and ValidatorDetector (XXE_VALIDATOR) in `factories`.
mod decoder;
mod factories;
mod parsers;
pub mod saml;

use super::Context;
use super::idioms::compiled;
use tree_sitter::Node;

pub const PATTERNS: &[&str] = &[
    parsers::DOCUMENT,
    parsers::SAX_PARSER,
    parsers::XML_READER,
    parsers::XPATH,
    parsers::STREAM_READER,
    decoder::DECODER,
    factories::DTD_TRANSFORM,
    factories::XSLT_TRANSFORM,
    factories::SCHEMA,
    factories::VALIDATOR,
];

/// Simple names of the classes the detectors look at; a file that writes none of them has nothing to report.
const MARKS: &[&str] = &[
    "DocumentBuilder",
    "SAXParser",
    "XMLReader",
    "XPath",
    "XMLInputFactory",
    "XMLDecoder",
    "TransformerFactory",
    "SchemaFactory",
    "Validator",
];

pub fn xml<'a>(context: &Context<'a>, declared: &[Node<'a>]) {
    if !context.wants(PATTERNS) || !MARKS.iter().any(|mark| context.file.text.contains(mark)) {
        return;
    }
    for class in declared.iter().copied() {
        let Some(own) = context.resolver.scope.names.get(&class.id()).cloned() else {
            continue;
        };
        let methods = compiled(context, &own, class);
        parsers::check(context, &own, &methods);
        factories::check(context, &own, &methods);
        decoder::check(context, class, &methods);
    }
}
