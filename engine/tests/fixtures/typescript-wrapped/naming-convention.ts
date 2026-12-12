import defaultThing from 'library';
import * as NameSpace from 'library';
import { named, default as DefaultAlias, 'default' as quotedDefault } from 'library';
import { z } from 'zod';
import { BaseSchema } from './schemas';

export const UserSchema = z.object({ name: z.string() });
const AdminSchema = UserSchema.extend({ role: z.string() });
const DerivedSchema = BaseSchema.extend({ extra: z.number() });
const NotASchema = makeThing();
let snake_case_name = 1;
var BadName = 2;
const UPPER_NAME = 3;
const __private = 4;
const _single = 5;
const { destructured_value, Other: renamed_value, withDefault_x = 1 } = source();
const [first_item, ...Rest_items] = list();
export const exported_value = 6;
const later_exported = 7;
export { later_exported, LaterClass as default };
export async function fetch_data(): Promise<void> {}
export function GET(): void {}
export function POST_extra(): void {}
function Helper_function(param_one: number, _ignored: string, __twice: boolean, this_value = 1, ...rest_args: number[]): void {}
const arrow = async (Arrow_param: string, { inner_key }: { inner_key: string }) => Arrow_param;
const named_expression = function Inner_name(): void {};
class LaterClass {}
abstract class bad_class<t_param, TGood> {
  private _private_field = 1;
  #hash_field = 2;
  protected protected_field = 3;
  static readonly STATIC_VALUE = 4;
  readonly 'quoted-key' = 5;
  42 = 6;
  abstract abstract_method(): void;
  abstract abstract_prop: string;
  override overridden_method(): void {}
  async async_method(): Promise<void> {}
  arrow_prop = (): void => {};
  get Getter_value(): number { return 1; }
  set Setter_value(value: number) {}
  accessor auto_accessor = 1;
  constructor(private readonly injected_service: string, public Public_param: number) {}
  render(): void {}
  method_with(Param_x: number): void {}
}
interface IBadInterface { prop_name: string; readonly READONLY_PROP: string; method_sig(): void; fn_prop: () => void; 'quoted-prop': string }
interface Generic_interface<in_param> { data_value: string }
type bad_alias = { key_name: string };
export type Exported_alias<T> = T;
enum bad_enum { first_member, SecondMember, 'quoted-member' = 3, 'Plain' = 4 }
export enum ExportedEnum { A }
const object_literal = {
  key_one: 1,
  KeyTwo: 2,
  'quoted-key': 3,
  method_one() {},
  async async_one() {},
  arrow_one: () => {},
  get getter_one() { return 1; },
  set setter_one(value: number) {},
  [computed_key]: 4,
  10: 5,
  0x10: 6,
  1e21: 7,
};
function withComponent(ItemComponent: ComponentType, Renderer: React.FC, PlainParam: string): void {}
declare module 'virtual' {
  const module_value: string;
  export default module_value;
}
declare function declared_fn(Declared_param: string): void;
namespace Inner_space { export const inner_const = 1; }
for (let loop_index = 0; loop_index < 1; loop_index += 1) {}
for (var var_index = 0; var_index < 1; var_index += 1) {}
if (true) { const block_value = 1; }
try {} catch (caught_error) {}
class Decorated { method(@dec decorated_param: string, @a() @b.c() /* note */ other_param?: string): void {} }
type Mapped = { [Key_in in keyof Source]: string };
type Inferred<T> = T extends Array<infer Item_type> ? Item_type : never;
interface WithFunctionTypes { paren_fn: (() => void); double_paren: ((() => void)); paren_ctor: (new () => void); 'paren-key': (() => void) }
function parenthesizedComponent(Foo: (FC), Bar: ((ComponentType)), Baz?: (React.FC), Qux: (FC | null) = null) {}
var type_exported = 1; export type { type_exported };
function Type_exported_fn() {} export { type Type_exported_fn };
import type { TypeOnly } from './types'; const FromTypeImport = TypeOnly.extend({});
import { type z as zodType } from 'zod'; const FromTypeZod = zodType.string();
function shadowed() { type z = 1; const ShadowedSchema = z.string(); }
class Halves { '\uD800' = 1; 'a\uD83D' = 2 }
class NewerLetters { '\u{a7cd}' = 1; 'a\u{1ad0}' = 2 }
