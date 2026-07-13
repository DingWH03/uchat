abstract class ContactItem {
  String get name;
  int get id;
}

class FriendInfo implements ContactItem {
  final int userId;
  final String username;
  final String avatarUrl;

  FriendInfo({
    required this.userId,
    required this.username,
    required this.avatarUrl,
  });

  factory FriendInfo.fromJson(Map<String, dynamic> json) {
    return FriendInfo(
      userId: json['user_id'] ?? 0,
      username: json['username'] ?? '',
      avatarUrl: json['avatar_url'] ?? '',
    );
  }

  @override
  String get name => username;
  @override
  int get id => userId;
}

class GroupInfo implements ContactItem {
  final int groupId;
  final String title;

  GroupInfo({
    required this.groupId,
    required this.title,
  });

  factory GroupInfo.fromJson(Map<String, dynamic> json) {
    return GroupInfo(
      groupId: json['group_id'] ?? 0,
      title: json['title'] ?? '',
    );
  }

  @override
  String get name => title;
  @override
  int get id => groupId;
}

class ChatMessage {
  final int messageId;
  final String messageType;
  final int senderId;
  final String message;
  final int timestamp;

  ChatMessage({
    required this.messageId,
    required this.messageType,
    required this.senderId,
    required this.message,
    required this.timestamp,
  });

  factory ChatMessage.fromJson(Map<String, dynamic> json) {
    return ChatMessage(
      messageId: json['message_id'] ?? 0,
      messageType: json['message_type'] ?? 'text',
      senderId: json['sender_id'] ?? 0,
      message: json['message'] ?? '',
      timestamp: json['timestamp'] ?? 0,
    );
  }
}
