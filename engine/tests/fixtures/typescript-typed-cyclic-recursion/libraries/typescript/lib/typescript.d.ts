export interface Type { flags: number; types?: Type[]; target?: Type; constraint?: Type; base?: Type }
export interface Node { kind: number; parent: Node; types?: Node[] }
export interface TypeChecker { getTypeArguments(type: Type): readonly Type[]; getBaseTypes(type: Type): Type[] }
