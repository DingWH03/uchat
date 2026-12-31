class FriendRequestItem {
  final int fromUserId;
  final String username;
  final String avatarUrl;

  const FriendRequestItem({
    required this.fromUserId,
    required this.username,
    required this.avatarUrl,
  });

  factory FriendRequestItem.fromJson(Map<String, dynamic> json) =>
      FriendRequestItem(
        fromUserId: json['from_user_id'] ?? 0,
        username: json['username'] ?? '',
        avatarUrl: json['avatar_url'] ?? '',
      );
}

class GroupMemberItem {
  final int userId;
  final String username;
  final String avatarUrl;
  final String role;

  const GroupMemberItem({
    required this.userId,
    required this.username,
    required this.avatarUrl,
    required this.role,
  });

  factory GroupMemberItem.fromJson(Map<String, dynamic> json) =>
      GroupMemberItem(
        userId: json['user_id'] ?? 0,
        username: json['username'] ?? '',
        avatarUrl: json['avatar_url'] ?? '',
        role: json['role'] ?? 'member',
      );
}

class UserDetailItem {
  final int userId;
  final String username;
  final String role;
  final String? avatarUrl;

  const UserDetailItem({
    required this.userId,
    required this.username,
    required this.role,
    this.avatarUrl,
  });

  factory UserDetailItem.fromJson(Map<String, dynamic> json) => UserDetailItem(
    userId: json['user_id'] ?? 0,
    username: json['username'] ?? '',
    role: (json['role'] ?? 'User').toString(),
    avatarUrl: json['avatar_url'] as String?,
  );
}

class GroupInfoItem {
  final int groupId;
  final String title;
  final String announcement;

  const GroupInfoItem({
    required this.groupId,
    required this.title,
    required this.announcement,
  });

  factory GroupInfoItem.fromJson(Map<String, dynamic> json) => GroupInfoItem(
    groupId: (json['group_id'] ?? 0) as int,
    title: (json['title'] ?? '').toString(),
    announcement: (json['announcement'] ?? '').toString(),
  );
}

class GroupJoinRequestItem {
  final int userId;
  final String username;
  final String avatarUrl;
  final int createdAt;

  const GroupJoinRequestItem({
    required this.userId,
    required this.username,
    required this.avatarUrl,
    required this.createdAt,
  });

  factory GroupJoinRequestItem.fromJson(Map<String, dynamic> json) =>
      GroupJoinRequestItem(
        userId: (json['user_id'] ?? 0) as int,
        username: (json['username'] ?? '').toString(),
        avatarUrl: (json['avatar_url'] ?? '').toString(),
        createdAt: (json['created_at'] ?? 0) as int,
      );
}
