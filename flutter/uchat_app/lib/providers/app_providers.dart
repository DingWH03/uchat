import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_riverpod/legacy.dart';

import '../models/social_models.dart';
import '../repositories/chat_repository.dart';
import '../services/log_service.dart';
import '../services/push_service.dart';
import '../services/settings_service.dart';
import '../src/rust/api/api.dart';

final settingsServiceProvider = Provider((ref) => SettingsService());

final logServiceProvider = Provider((ref) => LogService());

final appLocaleProvider = StateProvider<Locale>((ref) => const Locale('zh'));

final activeChatProvider = StateProvider<({int peerId, bool isGroup})?>(
  (ref) => null,
);

final chatRepositoryProvider = Provider((ref) => ChatRepository());

final pushServiceProvider = Provider<PushService>((ref) {
  return PushService(
    registerToken: (token, platform, provider) => ref
        .read(chatRepositoryProvider)
        .registerPushToken(token, platform, provider: provider),
    unregisterToken: (token) =>
        ref.read(chatRepositoryProvider).unregisterPushToken(token),
  );
});

final serverUrlProvider = FutureProvider<String>((ref) async {
  return ref.read(settingsServiceProvider).getServerUrl();
});

final clientStateProvider = FutureProvider<ClientStateDto>((ref) async {
  return ref.read(chatRepositoryProvider).getStateSnapshot();
});

final conversationsProvider =
    AsyncNotifierProvider<ConversationsNotifier, List<ConversationDto>>(
      ConversationsNotifier.new,
    );

class ConversationsNotifier extends AsyncNotifier<List<ConversationDto>> {
  @override
  Future<List<ConversationDto>> build() async {
    return ref.read(chatRepositoryProvider).getConversations();
  }

  Future<void> refresh() async {
    state = const AsyncLoading();
    state = await AsyncValue.guard(() async {
      await ref.read(chatRepositoryProvider).syncAll();
      return ref.read(chatRepositoryProvider).getConversations();
    });
  }
}

final contactsProvider =
    AsyncNotifierProvider<ContactsNotifier, ContactListDto>(
      ContactsNotifier.new,
    );

class ContactsNotifier extends AsyncNotifier<ContactListDto> {
  @override
  Future<ContactListDto> build() async {
    return ref.read(chatRepositoryProvider).getContactsLocal();
  }

  Future<void> refresh() async {
    state = const AsyncLoading();
    state = await AsyncValue.guard(() async {
      await ref.read(chatRepositoryProvider).refreshContacts();
      return ref.read(chatRepositoryProvider).getContactsLocal();
    });
  }
}

final friendRequestsProvider =
    AsyncNotifierProvider<FriendRequestsNotifier, FriendRequestOverviewItem>(
      FriendRequestsNotifier.new,
    );

class FriendRequestsNotifier extends AsyncNotifier<FriendRequestOverviewItem> {
  @override
  Future<FriendRequestOverviewItem> build() async {
    return ref.read(chatRepositoryProvider).getFriendRequestOverview();
  }

  Future<void> refresh() async {
    state = const AsyncLoading();
    state = await AsyncValue.guard(
      () => ref.read(chatRepositoryProvider).getFriendRequestOverview(),
    );
  }
}

final eventStreamProvider = StreamProvider<ClientEventDto>((ref) {
  return ref.read(chatRepositoryProvider).eventStream();
});
