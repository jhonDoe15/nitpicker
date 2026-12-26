import { IsInt, IsBoolean, IsString } from 'class-validator';
import { Type } from 'class-transformer';
import { z } from 'zod';
import { createZodDto } from 'nestjs-zod';
export class ListDto { @IsInt() limit!: number; @IsString() name!: string; }
export class PageDto { @Type(() => Number) @IsInt() page!: number; @IsBoolean() all!: boolean; }
export const UploadSchema = z.object({ duration: z.int32(), name: z.string() });
export class UploadDto extends createZodDto(UploadSchema) {}
export const CoercedSchema = z.object({ limit: z.coerce.number() });