import { Controller, Get, Query, Body, Param, Headers } from '@nestjs/common';
import { Like } from 'typeorm';
import { SearchDto } from './dto';
@Controller() class A { @Get() f(@Headers() @Body() dto: SearchDto, repo) { return repo.findByName(dto.name); } }
