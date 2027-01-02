import 'dart:typed_data';

import '../src/rust/api/api.dart';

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

class FriendRequestRecordItem {
  final int userId;
  final String username;
  final String avatarUrl;
  final String direction;
  final String status;
  final int createdAt;
  final int? handledAt;

  const FriendRequestRecordItem({
    required this.userId,
    required this.username,
    required this.avatarUrl,
    required this.direction,
    required this.status,
    this.createdAt = 0,
    this.handledAt,
  });

  bool get isIncoming => direction == 'incoming';
  bool get isPending => status == 'pending';
  bool get isAccepted => status == 'accepted';
  bool get isRejected => status == 'rejected';

  factory FriendRequestRecordItem.fromJson(Map<String, dynamic> json) =>
      FriendRequestRecordItem(
        userId: (json['user_id'] ?? 0) as int,
        username: (json['username'] ?? '').toString(),
        avatarUrl: (json['avatar_url'] ?? '').toString(),
        direction: (json['direction'] ?? 'incoming').toString(),
        status: (json['status'] ?? 'pending').toString(),
        createdAt: ((json['created_at'] ?? 0) as num).toInt(),
        handledAt: (json['handled_at'] as num?)?.toInt(),
      );
}

class FriendRequestOverviewItem {
  final List<FriendRequestRecordItem> incoming;
  final List<FriendRequestRecordItem> outgoing;
  final List<FriendRequestRecordItem> history;

  const FriendRequestOverviewItem({
    this.incoming = const [],
    this.outgoing = const [],
    this.history = const [],
  });

  bool get isEmpty => incoming.isEmpty && outgoing.isEmpty && history.isEmpty;
  int get pendingCount => incoming.length;

  factory FriendRequestOverviewItem.fromJson(Map<String, dynamic> json) {
    List<FriendRequestRecordItem> parseList(dynamic raw) =>
        ((raw as List<dynamic>?) ?? const [])
            .map(
              (e) =>
                  FriendRequestRecordItem.fromJson(e as Map<String, dynamic>),
            )
            .toList();
    return FriendRequestOverviewItem(
      incoming: parseList(json['incoming']),
      outgoing: parseList(json['outgoing']),
      history: parseList(json['history']),
    );
  }
}

class GroupMemberItem {
  final int userId;
  final String username;
  final String avatarUrl;
  final String role;
  final int? mutedUntil;

  const GroupMemberItem({
    required this.userId,
    required this.username,
    required this.avatarUrl,
    required this.role,
    this.mutedUntil,
  });

  bool get isMuted =>
      mutedUntil != null && mutedUntil! > DateTime.now().millisecondsSinceEpoch;

  factory GroupMemberItem.fromJson(Map<String, dynamic> json) =>
      GroupMemberItem(
        userId: json['user_id'] ?? 0,
        username: json['username'] ?? '',
        avatarUrl: json['avatar_url'] ?? '',
        role: json['role'] ?? 'member',
        mutedUntil: (json['muted_until'] as num?)?.toInt(),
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
  final bool muteAll;
  final int memberCount;

  const GroupInfoItem({
    required this.groupId,
    required this.title,
    required this.announcement,
    this.muteAll = false,
    this.memberCount = 0,
  });

  factory GroupInfoItem.fromJson(Map<String, dynamic> json) => GroupInfoItem(
    groupId: (json['group_id'] ?? 0) as int,
    title: (json['title'] ?? '').toString(),
    announcement: (json['announcement'] ?? '').toString(),
    muteAll: json['mute_all'] == true,
    memberCount: ((json['member_count'] ?? 0) as num).toInt(),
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

class GroupFileItem {
  final BigInt messageId;
  final int groupId;
  final int senderId;
  final String senderUsername;
  final String messageType;
  final String url;
  final String fileName;
  final int timestamp;

  const GroupFileItem({
    required this.messageId,
    required this.groupId,
    required this.senderId,
    required this.senderUsername,
    required this.messageType,
    required this.url,
    required this.fileName,
    required this.timestamp,
  });

  factory GroupFileItem.fromJson(Map<String, dynamic> json) => GroupFileItem(
    messageId: BigInt.from(json['message_id'] ?? 0),
    groupId: (json['group_id'] ?? 0) as int,
    senderId: (json['sender_id'] ?? 0) as int,
    senderUsername: (json['sender_username'] ?? '').toString(),
    messageType: (json['message_type'] ?? 'file').toString(),
    url: (json['url'] ?? '').toString(),
    fileName: (json['file_name'] ?? '').toString(),
    timestamp: ((json['timestamp'] ?? 0) as num).toInt(),
  );
}

class ReactionGroupItem {
  final String emoji;
  final List<int> userIds;

  const ReactionGroupItem({required this.emoji, required this.userIds});

  factory ReactionGroupItem.fromJson(Map<String, dynamic> json) =>
      ReactionGroupItem(
        emoji: (json['emoji'] ?? '').toString(),
        userIds: ((json['user_ids'] as List<dynamic>?) ?? const [])
            .map((e) => (e as num).toInt())
            .toList(),
      );
}

class ConversationReactionItem {
  final BigInt messageId;
  final bool isGroup;
  final List<ReactionGroupItem> reactions;

  const ConversationReactionItem({
    required this.messageId,
    required this.isGroup,
    required this.reactions,
  });

  factory ConversationReactionItem.fromJson(Map<String, dynamic> json) =>
      ConversationReactionItem(
        messageId: BigInt.from(json['message_id'] ?? 0),
        isGroup: json['is_group'] == true,
        reactions: ((json['reactions'] as List<dynamic>?) ?? const [])
            .map((e) => ReactionGroupItem.fromJson(e as Map<String, dynamic>))
            .toList(),
      );
}

class FavoriteMessageItem {
  final ChatMessageDto message;
  final int peerId;
  final bool isGroup;
  final int favoritedAt;

  const FavoriteMessageItem({
    required this.message,
    required this.peerId,
    required this.isGroup,
    required this.favoritedAt,
  });

  factory FavoriteMessageItem.fromJson(Map<String, dynamic> json) {
    final msg = json['message'] as Map<String, dynamic>? ?? const {};
    return FavoriteMessageItem(
      message: chatMessageFromJson(msg),
      peerId: (json['peer_id'] ?? 0) as int,
      isGroup: json['is_group'] == true,
      favoritedAt: ((json['favorited_at'] ?? 0) as num).toInt(),
    );
  }
}

ChatMessageDto chatMessageFromJson(Map<String, dynamic> json) {
  final replyId = json['reply_to_message_id'];
  final rawMentions = json['mentions'] as List<dynamic>? ?? const [];
  return ChatMessageDto(
    messageId: BigInt.from(json['message_id'] ?? 0),
    senderId: (json['sender_id'] ?? 0) as int,
    message: (json['message'] ?? '').toString(),
    timestamp: ((json['timestamp'] ?? 0) as num).toInt(),
    messageType: (json['message_type'] ?? 'text').toString(),
    replyToMessageId: replyId == null ? null : BigInt.from(replyId),
    mentions: Uint32List.fromList(
      rawMentions.map((e) => (e as num).toInt()).toList(),
    ),
  );
}

class UserSessionItem {
  final String sessionKey;
  final int createdAt;
  final String? ip;
  final String? device;
  final bool current;

  const UserSessionItem({
    required this.sessionKey,
    required this.createdAt,
    this.ip,
    this.device,
    required this.current,
  });

  factory UserSessionItem.fromJson(Map<String, dynamic> json) =>
      UserSessionItem(
        sessionKey: (json['session_key'] ?? '').toString(),
        createdAt: ((json['created_at'] ?? 0) as num).toInt(),
        ip: json['ip']?.toString(),
        device: json['device']?.toString(),
        current: json['current'] == true,
      );
}

class NotificationSettingsItem {
  final bool pushEnabled;
  final int? dndUntil;
  final bool notifyPrivate;
  final bool notifyGroup;
  final int? quietStartMinute;
  final int? quietEndMinute;
  final int timezoneOffsetMinutes;

  const NotificationSettingsItem({
    required this.pushEnabled,
    this.dndUntil,
    this.notifyPrivate = true,
    this.notifyGroup = true,
    this.quietStartMinute,
    this.quietEndMinute,
    this.timezoneOffsetMinutes = 0,
  });

  factory NotificationSettingsItem.fromJson(Map<String, dynamic> json) =>
      NotificationSettingsItem(
        pushEnabled: json['push_enabled'] != false,
        dndUntil: (json['dnd_until'] as num?)?.toInt(),
        notifyPrivate: json['notify_private'] != false,
        notifyGroup: json['notify_group'] != false,
        quietStartMinute: (json['quiet_start_minute'] as num?)?.toInt(),
        quietEndMinute: (json['quiet_end_minute'] as num?)?.toInt(),
        timezoneOffsetMinutes:
            (json['timezone_offset_minutes'] as num?)?.toInt() ?? 0,
      );
}

class ConversationMuteItem {
  final int peerId;
  final bool isGroup;
  final bool muted;
  final int? mutedUntil;

  const ConversationMuteItem({
    required this.peerId,
    required this.isGroup,
    required this.muted,
    this.mutedUntil,
  });

  factory ConversationMuteItem.fromJson(Map<String, dynamic> json) =>
      ConversationMuteItem(
        peerId: (json['peer_id'] ?? 0) as int,
        isGroup: json['is_group'] == true,
        muted: json['muted'] == true,
        mutedUntil: (json['muted_until'] as num?)?.toInt(),
      );
}

class GlobalSearchHitItem {
  final int peerId;
  final bool isGroup;
  final ChatMessageDto message;
  const GlobalSearchHitItem({
    required this.peerId,
    required this.isGroup,
    required this.message,
  });
  factory GlobalSearchHitItem.fromJson(Map<String, dynamic> json) =>
      GlobalSearchHitItem(
        peerId: (json['peer_id'] as num).toInt(),
        isGroup: json['is_group'] as bool? ?? false,
        message: chatMessageFromJson(
          json['message'] as Map<String, dynamic>? ?? const {},
        ),
      );
}
