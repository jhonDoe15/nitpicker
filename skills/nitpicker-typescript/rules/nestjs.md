# NestJS

Part of the [nitpicker-typescript](../SKILL.md) skill. Write these forms from the start; the gate is a backstop.

Applies when `@nestjs/core` is in `dependencies` or `peerDependencies`. Every other class, `enum`
and `interface` stays banned, and `domain/` has no classes at all: put these in `adapters/`.

- Classes only in NestJS's forms: decorated with `@Controller`, `@Injectable`, `@Module`, `@Catch`,
  `@WebSocketGateway`, `@Resolver`, `@Processor`, `@Scalar`, `@Plugin` or `@ValidatorConstraint`;
  implementing `CanActivate`, `PipeTransform`, `NestInterceptor`, `ExceptionFilter`,
  `NestMiddleware`, `CustomScalar` or `ValidatorConstraintInterface`; an exception extending a
  class whose name ends in `Exception` (`NotFoundException`); or a DTO.
- A DTO holds only decorated properties (`@IsString() readonly name!: string`), or extends
  `createZodDto(Schema)` or `PartialType(...)` (`PickType`, `OmitType`, `IntersectionType`): no
  methods, constructor, accessors or plain fields.
- Give a DTO field that holds another DTO both `@ValidateNested()` and `@Type(() => Item)`. Without them the rules of
  the inner class never run (`structure/skipped-request-validation`, report-only). Read a list body with
  `new ParseArrayPipe({ items: Item })`, and register `ValidationPipe` for the whole application.
- Take dependencies only as `private readonly` constructor parameters:
  `constructor(private readonly users: UsersService) {}`. No `@Inject()` on properties, and no
  `ModuleRef` lookups.
- Keep value imports of injected classes (`import { UsersService }`, not `import type`): with
  `emitDecoratorMetadata` NestJS reads the parameter types at run time.
