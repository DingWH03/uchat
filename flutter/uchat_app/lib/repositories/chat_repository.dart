import 'dart:convert';
import 'dart:io';

import 'package:path_provider/path_provider.dart';

import '../src/rust/api/api.dart';
import '../src/rust/api/api.dart' as rust_api;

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

  Future<List<ChatMessageDto>> queryLocalMessages({
    required int peerId,
    required bool isGroup,
    int? beforeTs,
    BigInt? beforeId,
    int limit = 50,
  }) =>
      rust_api.queryLocalMessages(
        peerId: peerId,
        isGroup: isGroup,
        beforeTs: beforeTs,
        beforeId: beforeId,
        limit: limit,
      );

  Future<void> sendMessage(int receiver, String message) =>
      rust_api.sendMessage(receiver: receiver, message: message);

  Future<void> sendGroupMessage(int groupId, String message) =>
      rust_api.sendGroupMessage(groupId: groupId, message: message);

  Future<ClientStateDto> getStateSnapshot() => rust_api.getStateSnapshot();

  Future<UserInfoDto> getMe() => rust_api.getMe();

  Future<void> updateProfile(String username) =>
      rust_api.updateProfile(username: username);

  Future<void> changePassword({
    required int userId,
    required String oldPassword,
    required String newPassword,
  }) =>
      rust_api.changePassword(
        userId: userId,
        oldPassword: oldPassword,
        newPassword: newPassword,
      );

  Future<String?> getLocalAvatarPath(int userId) =>
      rust_api.getLocalAvatarPath(userId: userId);

  Stream<ClientEventDto> eventStream() => rust_api.registerEventListener();

  ChatMessageDto? parseEventMessage(ClientEventDto event) {
    if (event.messageJson == null) return null;
    final json = jsonDecode(event.messageJson!) as Map<String, dynamic>;
    return ChatMessageDto(
      messageId: BigInt.from(json['message_id'] ?? 0),
      senderId: json['sender_id'] ?? 0,
      message: json['message'] ?? '',
      timestamp: json['timestamp'] ?? 0,
      messageType: json['message_type']?.toString() ?? 'text',
    );
  }
}
