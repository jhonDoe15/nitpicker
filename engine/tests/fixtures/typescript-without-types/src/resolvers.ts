import { Parent, Query, ResolveField, Resolver } from '@nestjs/graphql';

export const schema = gql`
  type Query {
    posts: [Post!]!
  }
`;

@Resolver(() => Post)
export class PostResolver {
  @Query(() => [Author])
  authors() {
    return [];
  }

  @ResolveField()
  comments(@Parent() post: Post) {
    return this.commentRepository.find({ where: { postId: post.id } });
  }
}

@Resolver(() => Profile)
export class ProfileResolver {
  @ResolveField()
  pictures(@Parent() profile: Profile) {
    return this.pictureRepository.find({ where: { profileId: profile.id } });
  }
}
