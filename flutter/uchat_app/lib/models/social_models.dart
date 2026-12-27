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
