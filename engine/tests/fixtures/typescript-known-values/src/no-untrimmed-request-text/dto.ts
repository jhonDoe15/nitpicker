import { Transform } from 'class-transformer';
export class SearchDto {
  name!: string;
  limit!: number;
  @Transform(({ value }) => value.trim()) city!: string;
}