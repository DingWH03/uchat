import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:path_provider/path_provider.dart';

import '../src/rust/api/api.dart';
import '../src/rust/api/api.dart' as rust_api;
import '../models/social_models.dart';

class ChatRepository {
  Future<String> getDataDir() async {
    final dir = await getApplicationSupportDirectory();
    final dataDir = Directory('${dir.path}/uchat_data');
    if (!await dataDir.exists()) {
      await dataDir.create(recursive: true);
    }
    return dataDir.path;
  }

  Future<void> initClient(String serverUrl) async {
    final dataDir = await getDataDir();
    await rust_api.initClient(serverUrl: serverUrl, dataDir: dataDir);
  }

  Future<void> resetClient(String serverUrl) async {
    final dataDir = await getDataDir();
    await rust_api.resetClient(serverUrl: serverUrl, dataDir: dataDir);
  }

  Future<String> login(int userid, String password) =>
      rust_api.login(userid: userid, password: password);

  Future<int> register(String username, String password) =>
      rust_api.register(username: username, password: password);

  Future<void> logout() => rust_api.logout();

  Future<void> connectWs() => rust_api.connectWs();

  Future<void> syncAll() => rust_api.syncAll();

  Future<List<ConversationDto>> getConversations() =>
      rust_api.getConversations();

  Future<ContactListDto> getContactsLocal() => rust_api.getContactsLocal();

  Future<void> refreshContacts() => rust_api.refreshContacts();

  Future<void> addFriend(int userId) => rust_api.addFriend(userId: userId);

  Future<int> createGroup(String name, List<int> members) =>
      rust_api.createGroup(name: name, members: members);

  Future<List<ChatMessageDto>> openConversation(int peerId, bool isGroup) =>
      rust_api.openConversation(peerId: peerId, isGroup: isGroup);

  Future<void> registerPushToken(
    String token,
    String platform, {
    String provider = 'jpush',
  }) => rust_api.registerPushToken(
    token: token,
    platform: platform,
    provider: provider,
  );

  Future<void> unregisterPushToken(String token) =>
      rust_api.unregisterPushToken(token: token);

  Future<void> sendTyping(int peerId, bool isGroup) =>
      rust_api.sendTyping(peerId: peerId, isGroup: isGroup);

  Future<void> editMessage(BigInt messageId, bool isGroup, String message) =>
      rust_api.editMessage(
        messageId: messageId,
        isGroup: isGroup,
        message: message,
      );

  Future<void> recallMessage(BigInt messageId, bool isGroup) =>
      rust_api.recallMessage(messageId: messageId, isGroup: isGroup);

  Future<List<ChatMessageDto>> queryLocalMessages({
    required int peerId,
    required bool isGroup,
    int? beforeTs,
    BigInt? beforeId,
    int limit = 50,
  }) => rust_api.queryLocalMessages(
    peerId: peerId,
    isGroup: isGroup,
    beforeTs: beforeTs,
    beforeId: beforeId,
    limit: limit,
  );

  Future<void> sendMessage(
    int receiver,
    String message, {
    BigInt? replyToMessageId,
  }) => rust_api.sendMessageWithReply(
    receiver: receiver,
    message: message,
    replyToMessageId: replyToMessageId,
  );

  Future<void> sendGroupMessage(
    int groupId,
    String message, {
    BigInt? replyToMessageId,
    List<int> mentions = const [],
  }) => rust_api.sendGroupMessageWithMeta(
    groupId: groupId,
    message: message,
    replyToMessageId: replyToMessageId,
    mentions: Uint32List.fromList(mentions),
  );

  Future<List<SearchMessageDto>> searchMessages({
    required String query,
    int? peerId,
    bool? isGroup,
    int? beforeTs,
    BigInt? beforeId,
    int limit = 50,
  }) => rust_api.searchMessages(
    query: query,
    peerId: peerId,
    isGroup: isGroup,
    beforeTs: beforeTs,
    beforeId: beforeId,
    limit: limit,
  );

  Future<ClientStateDto> getStateSnapshot() => rust_api.getStateSnapshot();

  Future<UserInfoDto> getMe() => rust_api.getMe();

  Future<void> updateProfile(String username) =>
      rust_api.updateProfile(username: username);

  Future<void> changePassword({
    required int userId,
    required String oldPassword,
    required String newPassword,
  }) => rust_api.changePassword(
    userId: userId,
    oldPassword: oldPassword,
    newPassword: newPassword,
  );

  Future<String?> getLocalAvatarPath(int userId) =>
      rust_api.getLocalAvatarPath(userId: userId);

  Stream<ClientEventDto> eventStream() => rust_api.registerEventListener();

  Future<Uint8List> readLocalFile(String path) async {
    final file = File(path);
    return file.readAsBytes();
  }

  Future<void> uploadAvatar(String fileName, List<int> bytes) => rust_api
      .uploadAvatar(fileName: fileName, data: Uint8List.fromList(bytes));

  Future<void> sendMediaMessage({
    required int peerId,
    required bool isGroup,
    required String fileName,
    required List<int> bytes,
  }) => rust_api.sendMediaMessage(
    peerId: peerId,
    isGroup: isGroup,
    fileName: fileName,
    data: Uint8List.fromList(bytes),
  );

  Future<bool> sendMediaMessageWithProgress({
    required BigInt uploadId,
    required int peerId,
    required bool isGroup,
    required String fileName,
    required List<int> bytes,
  }) => rust_api.sendMediaMessageWithProgress(
    uploadId: uploadId,
    peerId: peerId,
    isGroup: isGroup,
    fileName: fileName,
    data: Uint8List.fromList(bytes),
  );

  Future<bool> cancelMediaUpload(BigInt uploadId) =>
      rust_api.cancelMediaUpload(uploadId: uploadId);

  Future<FriendRequestOverviewItem> getFriendRequestOverview() async {
    final raw = await rust_api.getFriendRequestsJson();
    final map = jsonDecode(raw) as Map<String, dynamic>;
    return FriendRequestOverviewItem.fromJson(map);
  }

  Future<List<FriendRequestItem>> getFriendRequests() async {
    final overview = await getFriendRequestOverview();
    return overview.incoming
        .map(
          (e) => FriendRequestItem(
            fromUserId: e.userId,
            username: e.username,
            avatarUrl: e.avatarUrl,
          ),
        )
        .toList();
  }

  Future<void> acceptFriendRequest(int fromUserId) =>
      rust_api.acceptFriendRequest(fromUserId: fromUserId);

  Future<void> rejectFriendRequest(int fromUserId) =>
      rust_api.rejectFriendRequest(fromUserId: fromUserId);

  Future<void> removeFriend(int friendId) =>
      rust_api.removeFriend(friendId: friendId);

  Future<UserDetailItem> getFriendInfo(int userId) async {
    final raw = await rust_api.getFriendInfoJson(userId: userId);
    return UserDetailItem.fromJson(jsonDecode(raw) as Map<String, dynamic>);
  }

  Future<List<GroupMemberItem>> getGroupMembersDetail(int groupId) async {
    final raw = await rust_api.getGroupMembersDetailJson(groupId: groupId);
    final list = jsonDecode(raw) as List<dynamic>;
    return list
        .map((e) => GroupMemberItem.fromJson(e as Map<String, dynamic>))
        .toList();
  }

  Future<void> renameGroup(int groupId, String title) =>
      rust_api.renameGroup(groupId: groupId, title: title);

  Future<void> removeGroupMember(int groupId, int userId) =>
      rust_api.removeGroupMember(groupId: groupId, userId: userId);

  Future<void> setGroupRole(int groupId, int userId, String role) =>
      rust_api.setGroupRole(groupId: groupId, userId: userId, role: role);

  Future<GroupInfoItem> getGroupInfo(int groupId) async {
    final raw = await rust_api.getGroupInfoJson(groupId: groupId);
    return GroupInfoItem.fromJson(jsonDecode(raw) as Map<String, dynamic>);
  }

  Future<void> joinGroup(int groupId) => rust_api.joinGroup(groupId: groupId);

  Future<List<GroupJoinRequestItem>> getGroupJoinRequests(int groupId) async {
    final raw = await rust_api.getGroupJoinRequestsJson(groupId: groupId);
    final list = jsonDecode(raw) as List<dynamic>;
    return list
        .map((e) => GroupJoinRequestItem.fromJson(e as Map<String, dynamic>))
        .toList();
  }

  Future<void> reviewGroupJoinRequest(int groupId, int userId, bool approve) =>
      rust_api.reviewGroupJoinRequest(
        groupId: groupId,
        userId: userId,
        approve: approve,
      );

  Future<void> updateGroupAnnouncement(int groupId, String announcement) =>
      rust_api.updateGroupAnnouncement(
        groupId: groupId,
        announcement: announcement,
      );

  Future<List<GroupFileItem>> getGroupFiles({
    required int groupId,
    int? beforeTs,
    BigInt? beforeId,
    int limit = 50,
  }) async {
    final raw = await rust_api.getGroupFilesJson(
      groupId: groupId,
      beforeTs: beforeTs,
      beforeId: beforeId,
      limit: limit,
    );
    final list = jsonDecode(raw) as List<dynamic>;
    return list
        .map((e) => GroupFileItem.fromJson(e as Map<String, dynamic>))
        .toList();
  }

  Future<void> deleteGroupFile(int groupId, BigInt messageId) =>
      rust_api.deleteGroupFileJson(groupId: groupId, messageId: messageId);

  Future<void> setGroupMemberMute(int groupId, int userId, int? muteSeconds) =>
      rust_api.setGroupMemberMute(
        groupId: groupId,
        userId: userId,
        muteSeconds: muteSeconds == null ? null : BigInt.from(muteSeconds),
      );

  Future<void> setGroupMuteAll(int groupId, bool muted) =>
      rust_api.setGroupMuteAll(groupId: groupId, muted: muted);

  Future<Map<BigInt, List<ReactionGroupItem>>> listConversationReactions(
    int peerId,
    bool isGroup,
  ) async {
    final raw = await rust_api.listConversationReactionsJson(
      peerId: peerId,
      isGroup: isGroup,
    );
    return parseReactionUpdates(raw);
  }

  Map<BigInt, List<ReactionGroupItem>> parseReactionUpdates(String raw) {
    final list = jsonDecode(raw) as List<dynamic>;
    final map = <BigInt, List<ReactionGroupItem>>{};
    for (final item in list) {
      final update = ConversationReactionItem.fromJson(
        item as Map<String, dynamic>,
      );
      map[update.messageId] = update.reactions;
    }
    return map;
  }

  Future<List<ReactionGroupItem>> setMessageReaction(
    BigInt messageId,
    bool isGroup,
    String emoji,
    bool enabled,
  ) async {
    final raw = await rust_api.setMessageReactionJson(
      messageId: messageId,
      isGroup: isGroup,
      emoji: emoji,
      enabled: enabled,
    );
    final list = jsonDecode(raw) as List<dynamic>;
    return list
        .map((e) => ReactionGroupItem.fromJson(e as Map<String, dynamic>))
        .toList();
  }

  Future<void> setMessageFavorite(
    BigInt messageId,
    bool isGroup,
    bool favorite,
  ) => rust_api.setMessageFavorite(
    messageId: messageId,
    isGroup: isGroup,
    favorite: favorite,
  );

  Future<List<FavoriteMessageItem>> listFavorites({
    int? beforeTs,
    BigInt? beforeId,
    int limit = 50,
  }) async {
    final raw = await rust_api.listFavoritesJson(
      beforeTs: beforeTs,
      beforeId: beforeId,
      limit: limit,
    );
    final list = jsonDecode(raw) as List<dynamic>;
    return list
        .map((e) => FavoriteMessageItem.fromJson(e as Map<String, dynamic>))
        .toList();
  }

  Future<void> setMessagePin(BigInt messageId, bool isGroup, bool pinned) =>
      rust_api.setMessagePin(
        messageId: messageId,
        isGroup: isGroup,
        pinned: pinned,
      );

  Future<List<ChatMessageDto>> listPinnedMessages(
    int peerId,
    bool isGroup,
  ) async {
    final raw = await rust_api.listPinnedMessagesJson(
      peerId: peerId,
      isGroup: isGroup,
    );
    final list = jsonDecode(raw) as List<dynamic>;
    return list
        .map((e) => chatMessageFromJson(e as Map<String, dynamic>))
        .toList();
  }

  Future<void> forwardMessages({
    required List<({BigInt messageId, bool isGroup})> messages,
    required List<({int peerId, bool isGroup})> targets,
  }) async {
    final messagesJson = jsonEncode([
      for (final m in messages)
        {'message_id': m.messageId.toInt(), 'is_group': m.isGroup},
    ]);
    final targetsJson = jsonEncode([
      for (final t in targets) {'peer_id': t.peerId, 'is_group': t.isGroup},
    ]);
    await rust_api.forwardMessagesJson(
      messagesJson: messagesJson,
      targetsJson: targetsJson,
    );
  }

  Future<List<ChatMessageDto>> searchServerMessages({
    required int peerId,
    required bool isGroup,
    required String query,
    int? beforeTs,
    BigInt? beforeId,
    int limit = 50,
  }) => rust_api.searchServerMessages(
    peerId: peerId,
    isGroup: isGroup,
    query: query,
    beforeTs: beforeTs,
    beforeId: beforeId,
    limit: limit,
  );

  Future<List<GlobalSearchHitItem>> searchGlobalMessages({
    required String query,
    int? beforeTs,
    BigInt? beforeId,
    bool? beforeGroup,
    int limit = 50,
  }) async {
    final raw = await rust_api.searchGlobalMessagesJson(
      query: query,
      limit: limit,
    );
    return (jsonDecode(raw) as List)
        .map((e) => GlobalSearchHitItem.fromJson(e as Map<String, dynamic>))
        .toList();
  }

  Future<List<ChatMessageDto>> exportConversationMessages({
    required int peerId,
    required bool isGroup,
    int limit = 200,
  }) => rust_api.exportConversationMessages(
    peerId: peerId,
    isGroup: isGroup,
    limit: limit,
  );

  Future<NotificationSettingsItem> getNotificationSettings() async {
    final raw = await rust_api.getNotificationSettingsJson();
    return NotificationSettingsItem.fromJson(
      jsonDecode(raw) as Map<String, dynamic>,
    );
  }

  Future<NotificationSettingsItem> updateNotificationSettings({
    required bool pushEnabled,
    int? dndUntil,
    bool? notifyPrivate,
    bool? notifyGroup,
    int? quietStartMinute,
    int? quietEndMinute,
    int? timezoneOffsetMinutes,
  }) async {
    final raw = await rust_api.updateNotificationSettingsJson(
      pushEnabled: pushEnabled,
      dndUntil: dndUntil,
      notifyPrivate: notifyPrivate,
      notifyGroup: notifyGroup,
      quietStartMinute: quietStartMinute,
      quietEndMinute: quietEndMinute,
      timezoneOffsetMinutes: timezoneOffsetMinutes,
    );
    return NotificationSettingsItem.fromJson(
      jsonDecode(raw) as Map<String, dynamic>,
    );
  }

  Future<ConversationMuteItem> getConversationMute(
    int peerId,
    bool isGroup,
  ) async {
    final raw = await rust_api.getConversationMuteJson(
      peerId: peerId,
      isGroup: isGroup,
    );
    return ConversationMuteItem.fromJson(
      jsonDecode(raw) as Map<String, dynamic>,
    );
  }

  Future<ConversationMuteItem> setConversationMute({
    required int peerId,
    required bool isGroup,
    required bool muted,
    int? mutedUntil,
  }) async {
    final raw = await rust_api.setConversationMuteJson(
      peerId: peerId,
      isGroup: isGroup,
      muted: muted,
      mutedUntil: mutedUntil,
    );
    return ConversationMuteItem.fromJson(
      jsonDecode(raw) as Map<String, dynamic>,
    );
  }

  Future<List<UserSessionItem>> listSessions() async {
    final raw = await rust_api.listSessionsJson();
    final list = jsonDecode(raw) as List<dynamic>;
    return list
        .map((e) => UserSessionItem.fromJson(e as Map<String, dynamic>))
        .toList();
  }

  Future<void> revokeSession(String sessionKey) =>
      rust_api.revokeSession(sessionKey: sessionKey);

  ChatMessageDto? parseEventMessage(ClientEventDto event) {
    if (event.messageJson == null) return null;
    final json = jsonDecode(event.messageJson!) as Map<String, dynamic>;
    final replyId = json['reply_to_message_id'];
    final rawMentions = json['mentions'] as List<dynamic>? ?? const [];
    return ChatMessageDto(
      messageId: BigInt.from(json['message_id'] ?? 0),
      senderId: json['sender_id'] ?? 0,
      message: json['message'] ?? '',
      timestamp: json['timestamp'] ?? 0,
      messageType: json['message_type']?.toString() ?? 'text',
      replyToMessageId: replyId == null ? null : BigInt.from(replyId),
      mentions: Uint32List.fromList(
        rawMentions.map((e) => (e as num).toInt()).toList(),
      ),
    );
  }
}
