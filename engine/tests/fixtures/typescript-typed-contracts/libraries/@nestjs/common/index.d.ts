export declare function Controller(prefix?: string): ClassDecorator;
export declare function Get(path?: string): MethodDecorator;
export declare function Post(path?: string): MethodDecorator;
export declare function Body(): ParameterDecorator;
export declare function Req(): ParameterDecorator;
export declare class HttpException extends Error { constructor(message: string, status: number); }
export declare class NotFoundException extends HttpException { constructor(message?: string); }
export declare function Resolver(name?: string): ClassDecorator;
export declare function Injectable(): ClassDecorator;
export declare function Catch(...types: Function[]): ClassDecorator;
export declare function UseFilters(...filters: unknown[]): ClassDecorator & MethodDecorator;
export declare const APP_FILTER = "APP_FILTER";
export declare function Module(metadata: object): ClassDecorator;
