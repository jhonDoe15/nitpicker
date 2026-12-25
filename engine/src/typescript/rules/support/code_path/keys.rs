//! The visitor keys of typescript-eslint 8.71.1 (`@typescript-eslint/visitor-keys`): the fields ESLint walks of each node
//! type, in the order it walks them.

/// The fields of a node type in walk order; `None` for a type the table does not know.
pub fn keys(kind: &str) -> Option<&'static [&'static str]> {
    Some(match kind {
        "AccessorProperty" | "PropertyDefinition" => &["decorators", "key", "typeAnnotation", "value"],
        "ArrayExpression" => &["elements"],
        "ArrayPattern" => &["decorators", "elements", "typeAnnotation"],
        "ArrowFunctionExpression" => &["typeParameters", "params", "returnType", "body"],
        "AssignmentExpression" | "BinaryExpression" | "LogicalExpression" | "TSQualifiedName" => &["left", "right"],
        "AssignmentPattern" => &["decorators", "left", "right", "typeAnnotation"],
        "AwaitExpression"
        | "ExperimentalRestProperty"
        | "ExperimentalSpreadProperty"
        | "JSXSpreadAttribute"
        | "ReturnStatement"
        | "SpreadElement"
        | "ThrowStatement"
        | "UnaryExpression"
        | "UpdateExpression"
        | "YieldExpression" => &["argument"],
        "BlockStatement" | "ClassBody" | "Program" | "StaticBlock" | "TSInterfaceBody" | "TSModuleBlock" => &["body"],
        "BreakStatement" | "ContinueStatement" => &["label"],
        "CallExpression" | "NewExpression" => &["callee", "typeArguments", "arguments"],
        "CatchClause" => &["param", "body"],
        "ChainExpression"
        | "Decorator"
        | "ExpressionStatement"
        | "JSXExpressionContainer"
        | "JSXSpreadChild"
        | "TSExportAssignment"
        | "TSExternalModuleReference"
        | "TSNonNullExpression" => &["expression"],
        "ClassDeclaration" | "ClassExpression" => &[
            "decorators",
            "id",
            "typeParameters",
            "superClass",
            "superTypeArguments",
            "implements",
            "body",
        ],
        "ConditionalExpression" | "IfStatement" => &["test", "consequent", "alternate"],
        "DoWhileStatement" => &["body", "test"],
        "ExportAllDeclaration" => &["exported", "source", "attributes"],
        "ExportDefaultDeclaration" => &["declaration"],
        "ExportNamedDeclaration" => &["declaration", "specifiers", "source", "attributes"],
        "ExportSpecifier" => &["local", "exported"],
        "ForInStatement" | "ForOfStatement" => &["left", "right", "body"],
        "ForStatement" => &["init", "test", "update", "body"],
        "FunctionDeclaration" | "FunctionExpression" | "TSDeclareFunction" => {
            &["id", "typeParameters", "params", "returnType", "body"]
        }
        "Identifier" => &["decorators", "typeAnnotation"],
        "ImportAttribute" | "Property" | "TSAbstractMethodDefinition" => &["key", "value"],
        "ImportDeclaration" => &["specifiers", "source", "attributes"],
        "ImportDefaultSpecifier" | "ImportNamespaceSpecifier" => &["local"],
        "ImportExpression" => &["source", "options"],
        "ImportSpecifier" => &["imported", "local"],
        "JSXAttribute" => &["name", "value"],
        "JSXClosingElement" => &["name"],
        "JSXElement" => &["openingElement", "children", "closingElement"],
        "JSXFragment" => &["openingFragment", "children", "closingFragment"],
        "JSXMemberExpression" | "MemberExpression" => &["object", "property"],
        "JSXNamespacedName" => &["namespace", "name"],
        "JSXOpeningElement" => &["name", "typeArguments", "attributes"],
        "LabeledStatement" => &["label", "body"],
        "MetaProperty" => &["meta", "property"],
        "MethodDefinition" => &["decorators", "key", "value"],
        "ObjectExpression" => &["properties"],
        "ObjectPattern" => &["decorators", "properties", "typeAnnotation"],
        "RestElement" => &["decorators", "argument", "typeAnnotation"],
        "SequenceExpression" => &["expressions"],
        "SwitchCase" => &["test", "consequent"],
        "SwitchStatement" => &["discriminant", "cases"],
        "TSAbstractAccessorProperty" | "TSAbstractPropertyDefinition" => &["decorators", "key", "typeAnnotation"],
        "TSArrayType" => &["elementType"],
        "TSAsExpression" | "TSSatisfiesExpression" => &["expression", "typeAnnotation"],
        "TSCallSignatureDeclaration" | "TSConstructSignatureDeclaration" | "TSConstructorType" | "TSFunctionType" => {
            &["typeParameters", "params", "returnType"]
        }
        "TSClassImplements" | "TSInstantiationExpression" | "TSInterfaceHeritage" => &["expression", "typeArguments"],
        "TSConditionalType" => &["checkType", "extendsType", "trueType", "falseType"],
        "TSEmptyBodyFunctionExpression" => &["id", "typeParameters", "params", "returnType"],
        "TSEnumBody" | "TSTypeLiteral" => &["members"],
        "TSEnumDeclaration" | "TSModuleDeclaration" => &["id", "body"],
        "TSEnumMember" => &["id", "initializer"],
        "TSImportEqualsDeclaration" => &["id", "moduleReference"],
        "TSImportType" => &["source", "options", "qualifier", "typeArguments"],
        "TSIndexSignature" => &["parameters", "typeAnnotation"],
        "TSIndexedAccessType" => &["objectType", "indexType"],
        "TSInferType" => &["typeParameter"],
        "TSInterfaceDeclaration" => &["id", "typeParameters", "extends", "body"],
        "TSIntersectionType" | "TSUnionType" => &["types"],
        "TSLiteralType" => &["literal"],
        "TSMappedType" => &["key", "constraint", "nameType", "typeAnnotation"],
        "TSMethodSignature" => &["key", "typeParameters", "params", "returnType"],
        "TSNamedTupleMember" => &["label", "elementType"],
        "TSNamespaceExportDeclaration" => &["id"],
        "TSOptionalType" | "TSRestType" | "TSTypeAnnotation" | "TSTypeOperator" => &["typeAnnotation"],
        "TSParameterProperty" => &["decorators", "parameter"],
        "TSPropertySignature" => &["key", "typeAnnotation"],
        "TSTemplateLiteralType" => &["quasis", "types"],
        "TSTupleType" => &["elementTypes"],
        "TSTypeAliasDeclaration" => &["id", "typeParameters", "typeAnnotation"],
        "TSTypeAssertion" => &["typeAnnotation", "expression"],
        "TSTypeParameter" => &["name", "constraint", "default"],
        "TSTypeParameterDeclaration" | "TSTypeParameterInstantiation" => &["params"],
        "TSTypePredicate" => &["parameterName", "typeAnnotation"],
        "TSTypeQuery" => &["exprName", "typeArguments"],
        "TSTypeReference" => &["typeName", "typeArguments"],
        "TaggedTemplateExpression" => &["tag", "typeArguments", "quasi"],
        "TemplateLiteral" => &["quasis", "expressions"],
        "TryStatement" => &["block", "handler", "finalizer"],
        "VariableDeclaration" => &["declarations"],
        "VariableDeclarator" => &["id", "init"],
        "WhileStatement" => &["test", "body"],
        "WithStatement" => &["object", "body"],
        "DebuggerStatement" | "EmptyStatement" | "JSXClosingFragment" | "JSXEmptyExpression" | "JSXIdentifier"
        | "JSXOpeningFragment" | "JSXText" | "Literal" | "PrivateIdentifier" | "Super" | "TSAbstractKeyword"
        | "TSAnyKeyword" | "TSAsyncKeyword" | "TSBigIntKeyword" | "TSBooleanKeyword" | "TSDeclareKeyword"
        | "TSExportKeyword" | "TSIntrinsicKeyword" | "TSNeverKeyword" | "TSNullKeyword" | "TSNumberKeyword"
        | "TSObjectKeyword" | "TSPrivateKeyword" | "TSProtectedKeyword" | "TSPublicKeyword" | "TSReadonlyKeyword"
        | "TSStaticKeyword" | "TSStringKeyword" | "TSSymbolKeyword" | "TSThisType" | "TSUndefinedKeyword"
        | "TSUnknownKeyword" | "TSVoidKeyword" | "TemplateElement" | "ThisExpression" => &[],
        _ => return None,
    })
}
