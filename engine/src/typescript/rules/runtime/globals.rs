//! The variables ESLint declares in the global scope of every file: the built-in globals of the configured
//! ECMAScript version, which have no definitions, and the library names the TypeScript scope manager adds.
use crate::typescript::rules::support::view::Node;

const BUILT_INS: [&str; 217] = [
    "AggregateError", "AggregateErrorConstructor", "Array", "ArrayBuffer", "ArrayBufferConstructor",
    "ArrayBufferLike", "ArrayBufferTypes", "ArrayBufferView", "ArrayConstructor", "ArrayIterator", "ArrayLike",
    "AsyncDisposable", "AsyncDisposableStack", "AsyncDisposableStackConstructor", "AsyncGenerator",
    "AsyncGeneratorFunction", "AsyncGeneratorFunctionConstructor", "AsyncIterable", "AsyncIterableIterator",
    "AsyncIterator", "AsyncIteratorObject", "Atomics", "Awaited", "BigInt", "BigInt64Array",
    "BigInt64ArrayConstructor", "BigIntConstructor", "BigIntToLocaleStringOptions", "BigUint64Array",
    "BigUint64ArrayConstructor", "Boolean", "BooleanConstructor", "BuiltinIteratorReturn", "CallableFunction",
    "Capitalize", "ClassAccessorDecoratorContext", "ClassAccessorDecoratorResult", "ClassAccessorDecoratorTarget",
    "ClassDecorator", "ClassDecoratorContext", "ClassFieldDecoratorContext", "ClassGetterDecoratorContext",
    "ClassMemberDecoratorContext", "ClassMethodDecoratorContext", "ClassSetterDecoratorContext", "ConcatArray",
    "ConstructorParameters", "DataView", "DataViewConstructor", "Date", "DateConstructor", "DecoratorContext",
    "DecoratorMetadata", "DecoratorMetadataObject", "Disposable", "DisposableStack", "DisposableStackConstructor",
    "Error", "ErrorConstructor", "ErrorOptions", "EvalError", "EvalErrorConstructor", "Exclude", "Extract",
    "FinalizationRegistry", "FinalizationRegistryConstructor", "FlatArray", "Float16Array", "Float16ArrayConstructor",
    "Float32Array", "Float32ArrayConstructor", "Float64Array", "Float64ArrayConstructor", "Function",
    "FunctionConstructor", "Generator", "GeneratorFunction", "GeneratorFunctionConstructor", "IArguments",
    "ImportAssertions", "ImportAttributes", "ImportCallOptions", "ImportMeta", "Infinity", "InstanceType",
    "Int16Array", "Int16ArrayConstructor", "Int32Array", "Int32ArrayConstructor", "Int8Array", "Int8ArrayConstructor",
    "Intl", "Iterable", "IterableIterator", "Iterator", "IteratorObject", "IteratorObjectConstructor",
    "IteratorResult", "IteratorReturnResult", "IteratorYieldResult", "JSON", "Lowercase", "Map", "MapConstructor",
    "MapIterator", "Math", "MethodDecorator", "NaN", "NewableFunction", "NoInfer", "NonNullable", "Number",
    "NumberConstructor", "Object", "ObjectConstructor", "Omit", "OmitThisParameter", "ParameterDecorator",
    "Parameters", "Partial", "Pick", "Promise", "PromiseConstructor", "PromiseConstructorLike",
    "PromiseFulfilledResult", "PromiseLike", "PromiseRejectedResult", "PromiseSettledResult", "PromiseWithResolvers",
    "PropertyDecorator", "PropertyDescriptor", "PropertyDescriptorMap", "PropertyKey", "Proxy", "ProxyConstructor",
    "ProxyHandler", "RangeError", "RangeErrorConstructor", "Readonly", "ReadonlyArray", "ReadonlyMap", "ReadonlySet",
    "ReadonlySetLike", "Record", "ReferenceError", "ReferenceErrorConstructor", "Reflect", "RegExp",
    "RegExpConstructor", "RegExpExecArray", "RegExpIndicesArray", "RegExpMatchArray", "RegExpStringIterator",
    "Required", "ReturnType", "Set", "SetConstructor", "SetIterator", "SharedArrayBuffer",
    "SharedArrayBufferConstructor", "String", "StringConstructor", "StringIterator", "SuppressedError",
    "SuppressedErrorConstructor", "Symbol", "SymbolConstructor", "SyntaxError", "SyntaxErrorConstructor",
    "TemplateStringsArray", "Temporal", "ThisParameterType", "ThisType", "TypeError", "TypeErrorConstructor",
    "TypedPropertyDescriptor", "URIError", "URIErrorConstructor", "Uint16Array", "Uint16ArrayConstructor",
    "Uint32Array", "Uint32ArrayConstructor", "Uint8Array", "Uint8ArrayConstructor", "Uint8ClampedArray",
    "Uint8ClampedArrayConstructor", "Uncapitalize", "Uppercase", "WeakKey", "WeakKeyTypes", "WeakMap",
    "WeakMapConstructor", "WeakRef", "WeakRefConstructor", "WeakSet", "WeakSetConstructor", "const", "constructor",
    "decodeURI", "decodeURIComponent", "encodeURI", "encodeURIComponent", "escape", "eval", "globalThis",
    "hasOwnProperty", "isFinite", "isNaN", "isPrototypeOf", "parseFloat", "parseInt", "propertyIsEnumerable",
    "toLocaleString", "toString", "undefined", "unescape", "valueOf",
];

const BUILT_IN_VALUES: [&str; 74] = [
    "AggregateError", "Array", "ArrayBuffer", "AsyncDisposableStack", "Atomics", "BigInt", "BigInt64Array", "BigUint64Array",
    "Boolean", "DataView", "Date", "DisposableStack", "Error", "EvalError", "FinalizationRegistry", "Float16Array",
    "Float32Array", "Float64Array", "Function", "Infinity", "Int16Array", "Int32Array", "Int8Array", "Intl", "Iterator",
    "JSON", "Map", "Math", "NaN", "Number", "Object", "Promise", "Proxy", "RangeError", "ReferenceError", "Reflect",
    "RegExp", "Set", "SharedArrayBuffer", "String", "SuppressedError", "Symbol", "SyntaxError", "Temporal", "TypeError",
    "URIError", "Uint16Array", "Uint32Array", "Uint8Array", "Uint8ClampedArray", "WeakMap", "WeakRef", "WeakSet", "const",
    "constructor", "decodeURI", "decodeURIComponent", "encodeURI", "encodeURIComponent", "escape", "eval", "globalThis",
    "hasOwnProperty", "isFinite", "isNaN", "isPrototypeOf", "parseFloat", "parseInt", "propertyIsEnumerable",
    "toLocaleString", "toString", "undefined", "unescape", "valueOf",
];

/// Whether a name used as a value resolves to a built-in global once no declaration in the file does: the library
/// names that are only types (`Partial`, `ArrayConstructor`) leave a value use unresolved.
pub fn is_built_in_value(name: &str) -> bool {
    BUILT_IN_VALUES.binary_search(&name).is_ok()
}

/// Whether a name resolves to a built-in global once no declaration in the file does.
pub fn is_built_in(name: &str) -> bool {
    BUILT_INS.binary_search(&name).is_ok()
}

/// The nearest function that is not an arrow function: the scope of an implicit `arguments` variable.
pub fn arguments_owner(node: Node) -> Option<Node> {
    std::iter::once(node).chain(node.ancestors()).find(|candidate| {
        matches!(candidate.kind(), "FunctionDeclaration" | "FunctionExpression")
    })
}
