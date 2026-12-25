//! Settings objects that are handed straight to a request client, which calls the address it is given.
use super::super::module::Module;
use super::key_text;
use oxc_ast::AstKind;
use oxc_ast::ast::Expression;
use oxc_semantic::NodeId;
use oxc_span::GetSpan;

const CLIENTS: [&str; 16] = [
    "axios",
    "redaxios",
    "ky",
    "ky-universal",
    "ofetch",
    "got",
    "wretch",
    "@apollo/client",
    "apollo-boost",
    "graphql-request",
    "graphql-ws",
    "urql",
    "@urql/core",
    "socket.io-client",
    "openapi-fetch",
    "@trpc/client",
];
const ADDRESSES: [&str; 6] = ["baseURL", "baseUrl", "prefixUrl", "prefix", "uri", "url"];

fn is_client(module: &Module, callee: &Expression) -> bool {
    let mut root = callee.get_inner_expression();
    while let Expression::StaticMemberExpression(member) = root {
        root = member.object.get_inner_expression();
    }
    let Expression::Identifier(identifier) = root else {
        return false;
    };
    let Some((source, _)) = module.symbol(identifier).and_then(|symbol| module.imported(symbol)) else {
        return false;
    };
    CLIENTS.iter().any(|client| {
        source
            .strip_prefix(client)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    })
}

/// The node is the address a request client is given.
pub fn is_address(module: &Module, id: NodeId) -> bool {
    let mut inner = id;
    let mut is_address = false;
    loop {
        let start = module.span(inner).start;
        let (above, kind) = module.above(inner);
        match kind {
            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) | AstKind::Program(_) => {
                return false;
            }
            AstKind::ObjectProperty(property) => {
                is_address |= key_text(&property.key).is_some_and(|key| ADDRESSES.contains(&key.as_str()));
            }
            AstKind::CallExpression(call) if call.arguments.iter().any(|each| each.span().start == start) => {
                return is_address && is_client(module, &call.callee);
            }
            AstKind::NewExpression(new) if new.arguments.iter().any(|each| each.span().start == start) => {
                return is_address && is_client(module, &new.callee);
            }
            _ => {}
        }
        inner = above;
    }
}
