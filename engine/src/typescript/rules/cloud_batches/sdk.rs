use super::super::patterns::syntax::{resolve_constant, string_value, unwrapped};
use super::super::support::scope::{DefKind, Scopes};
use super::super::support::view::Node;
use super::super::writes::syntax::member_name;

pub struct Operation {
    pub module: &'static str,
    pub client: &'static str,
    pub command: &'static str,
    pub fields: &'static [&'static str],
}

const OPERATIONS: &[Operation] = &[
    Operation {
        module: "@aws-sdk/client-dynamodb",
        client: "DynamoDBClient",
        command: "BatchWriteItemCommand",
        fields: &["UnprocessedItems"],
    },
    Operation {
        module: "@aws-sdk/lib-dynamodb",
        client: "DynamoDBDocumentClient",
        command: "BatchWriteCommand",
        fields: &["UnprocessedItems"],
    },
    Operation {
        module: "@aws-sdk/client-s3",
        client: "S3Client",
        command: "DeleteObjectsCommand",
        fields: &["Errors"],
    },
    Operation {
        module: "@aws-sdk/client-sqs",
        client: "SQSClient",
        command: "SendMessageBatchCommand",
        fields: &["Failed"],
    },
    Operation {
        module: "@aws-sdk/client-sqs",
        client: "SQSClient",
        command: "DeleteMessageBatchCommand",
        fields: &["Failed"],
    },
    Operation {
        module: "@aws-sdk/client-sqs",
        client: "SQSClient",
        command: "ChangeMessageVisibilityBatchCommand",
        fields: &["Failed"],
    },
    Operation {
        module: "@aws-sdk/client-kinesis",
        client: "KinesisClient",
        command: "PutRecordsCommand",
        fields: &["FailedRecordCount", "Records"],
    },
    Operation {
        module: "@aws-sdk/client-firehose",
        client: "FirehoseClient",
        command: "PutRecordBatchCommand",
        fields: &["FailedPutCount", "RequestResponses"],
    },
];

pub(super) fn imported(scopes: &Scopes, node: Node, module: &str, export: &str) -> bool {
    let node = resolve_constant(scopes, unwrapped(node));
    if node.is("MemberExpression") && member_name(node).as_deref() == Some(export) {
        return node
            .node("object")
            .is_some_and(|object| namespace(scopes, object, module));
    }
    let Some(symbol) = scopes.variable_named(node).filter(|_| node.is("Identifier")) else {
        return false;
    };
    let definitions = scopes.defs(symbol);
    let [definition] = definitions.as_slice() else {
        return false;
    };
    if definition.kind != DefKind::ImportBinding || !definition.node.is("ImportSpecifier") {
        return false;
    }
    let declaration = definition.node.parent();
    declaration
        .and_then(|node| string_value(node.node("source")))
        .as_deref()
        == Some(module)
        && definition.node.node("imported").is_some_and(|name| {
            name.name().as_deref() == Some(export) || string_value(Some(name)).as_deref() == Some(export)
        })
}

fn namespace(scopes: &Scopes, node: Node, module: &str) -> bool {
    let node = resolve_constant(scopes, unwrapped(node));
    let Some(symbol) = scopes.variable_named(node).filter(|_| node.is("Identifier")) else {
        return false;
    };
    let definitions = scopes.defs(symbol);
    let [definition] = definitions.as_slice() else {
        return false;
    };
    definition.kind == DefKind::ImportBinding
        && definition.node.is("ImportNamespaceSpecifier")
        && definition
            .node
            .parent()
            .and_then(|declaration| string_value(declaration.node("source")))
            .as_deref()
            == Some(module)
}

fn stated_client(scopes: &Scopes, node: Node, operation: &Operation) -> bool {
    let Some(symbol) = scopes.variable_named(node).filter(|_| node.is("Identifier")) else {
        return false;
    };
    let definitions = scopes.defs(symbol);
    let [definition] = definitions.as_slice() else {
        return false;
    };
    if definition.kind != DefKind::Parameter {
        return false;
    }
    let annotation = definition
        .name
        .node("typeAnnotation")
        .and_then(|node| node.node("typeAnnotation"));
    annotation
        .filter(|node| node.is("TSTypeReference"))
        .and_then(|node| node.node("typeName"))
        .is_some_and(|name| {
            imported(scopes, name, operation.module, operation.client) && super::stable::constructor(scopes, name)
        })
}

fn client(scopes: &Scopes, node: Node, operation: &Operation) -> bool {
    if !super::stable::unchanged(scopes, node, node) {
        return false;
    }
    let node = resolve_constant(scopes, unwrapped(node));
    if stated_client(scopes, node, operation) {
        return true;
    }
    if node.is("NewExpression") {
        return node.node("callee").is_some_and(|callee| {
            imported(scopes, callee, operation.module, operation.client) && super::stable::constructor(scopes, callee)
        });
    }
    let Some(callee) = node.node("callee").filter(|_| node.is("CallExpression")) else {
        return false;
    };
    operation.client == "DynamoDBDocumentClient"
        && member_name(callee).as_deref() == Some("from")
        && callee.node("object").is_some_and(|owner| {
            imported(scopes, owner, operation.module, operation.client) && super::stable::constructor(scopes, owner)
        })
        && node.nodes("arguments").first().is_some_and(|base| {
            super::stable::unchanged(scopes, *base, node)
                && resolve_constant(scopes, *base)
                    .node("callee")
                    .is_some_and(|constructor| {
                        imported(scopes, constructor, "@aws-sdk/client-dynamodb", "DynamoDBClient")
                            && super::stable::constructor(scopes, constructor)
                    })
        })
}

pub fn operation(scopes: &Scopes, call: Node) -> Option<&'static Operation> {
    let callee = unwrapped(call.node("callee")?);
    if !callee.is("MemberExpression") || member_name(callee).as_deref() != Some("send") {
        return None;
    }
    let arguments = call.nodes("arguments");
    if arguments.len() > 2 || arguments.iter().any(|argument| argument.is("SpreadElement")) {
        return None;
    }
    if arguments.get(1).is_some_and(|options| !options.is("ObjectExpression")) {
        return None;
    }
    let argument = *arguments.first()?;
    if !super::stable::unchanged(scopes, argument, call) {
        return None;
    }
    let command = resolve_constant(scopes, argument);
    let constructor = command.node("callee").filter(|_| command.is("NewExpression"))?;
    OPERATIONS.iter().find(|operation| {
        imported(scopes, constructor, operation.module, operation.command)
            && super::stable::constructor(scopes, constructor)
            && callee
                .node("object")
                .is_some_and(|owner| client(scopes, owner, operation))
    })
}
