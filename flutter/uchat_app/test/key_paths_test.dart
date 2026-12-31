import 'dart:typed_data';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:uchat_app/l10n/app_strings.dart';
import 'package:uchat_app/models/social_models.dart';
import 'package:uchat_app/providers/app_providers.dart';
import 'package:uchat_app/repositories/chat_repository.dart';
import 'package:uchat_app/screens/chat_screen.dart';
import 'package:uchat_app/screens/login_screen.dart';
import 'package:uchat_app/screens/main_shell.dart';
import 'package:uchat_app/screens/profile_tab.dart';
import 'package:uchat_app/services/log_service.dart';
import 'package:uchat_app/services/push_service.dart';
import 'package:uchat_app/services/settings_service.dart';
import 'package:uchat_app/src/rust/api/api.dart';
import 'package:uchat_app/widgets/message_bubble.dart';

class _FakePushSdk implements PushSdk {
  @override
  bool get isSupported => true;

  @override
  String get platform => 'android';

  @override
  Future<void> setup({
    required String appKey,
    required bool production,
    required String channel,
    required bool debug,
  }) async {}

  @override
  void requestNotificationPermission() {}

  @override
  void addOnConnected(Future<void> Function() onConnected) {}

  @override
  Future<String> getRegistrationId() async => 'rid-login';
}

class _FakeLogService extends LogService {
  @override
  String? logPath() => '/tmp/uchat.log';

  @override
  String? logTail({int maxLines = 300, int maxBytes = 48 * 1024}) =>
      '2026-12-30T00:00:00.000Z [info] uchat::test: token=<redacted>';
}

class _FakeSettings extends SettingsService {
  @override
  Future<String> getServerUrl() async => 'http://127.0.0.1:25597';

  @override
  Future<String> getLocaleCode() async => 'zh';
}

class _FakeRepository extends ChatRepository {
  bool loginFails = false;
  bool sendFails = false;
  bool loggedIn = false;
  final List<String> sentMessages = [];
  final List<String> typingCalls = [];
  final List<BigInt> recalledMessages = [];
  final List<String> editedMessages = [];
  List<ChatMessageDto> messages = [];

  @override
  Future<void> initClient(String serverUrl) async {}

  @override
  Future<void> resetClient(String serverUrl) async {}

  @override
  Future<String> login(int userid, String password) async {
    if (loginFails) throw Exception('invalid credentials');
    loggedIn = true;
    return 'session-token';
  }

  @override
  Future<void> logout() async {
    loggedIn = false;
  }

  @override
  Future<void> connectWs() async {}

  @override
  Future<void> syncAll() async {}

  @override
  Future<List<ConversationDto>> getConversations() async => [];

  @override
  Future<ContactListDto> getContactsLocal() async =>
      const ContactListDto(friends: [], groups: []);

  @override
  Future<void> refreshContacts() async {}

  @override
  Future<List<FriendRequestItem>> getFriendRequests() async => [];

  @override
  Future<ClientStateDto> getStateSnapshot() async => ClientStateDto(
    loggedIn: loggedIn,
    userId: loggedIn ? 1 : null,
    username: loggedIn ? 'alice' : null,
  );

  @override
  Future<String?> getLocalAvatarPath(int userId) async => null;

  @override
  Stream<ClientEventDto> eventStream() => const Stream.empty();

  @override
  Future<List<ChatMessageDto>> openConversation(
    int peerId,
    bool isGroup,
  ) async => messages;

  @override
  Future<List<ChatMessageDto>> queryLocalMessages({
    required int peerId,
    required bool isGroup,
    int? beforeTs,
    BigInt? beforeId,
    int limit = 50,
  }) async => const [];

  @override
  Future<void> sendMessage(
    int receiver,
    String message, {
    BigInt? replyToMessageId,
  }) async {
    if (sendFails) throw Exception('network down');
    sentMessages.add(message);
  }

  @override
  Future<void> sendGroupMessage(
    int groupId,
    String message, {
    BigInt? replyToMessageId,
    List<int> mentions = const [],
  }) async {
    if (sendFails) throw Exception('network down');
    sentMessages.add(message);
  }

  @override
  Future<void> sendTyping(int peerId, bool isGroup) async {
    typingCalls.add('$peerId:$isGroup');
  }

  @override
  Future<void> editMessage(
    BigInt messageId,
    bool isGroup,
    String message,
  ) async {
    editedMessages.add(message);
  }

  @override
  Future<void> recallMessage(BigInt messageId, bool isGroup) async {
    recalledMessages.add(messageId);
  }
}

Widget _wrap(
  Widget home,
  _FakeRepository repo, {
  PushService? pushService,
  LogService? logService,
}) {
  return ProviderScope(
    overrides: [
      chatRepositoryProvider.overrideWithValue(repo),
      settingsServiceProvider.overrideWithValue(_FakeSettings()),
      if (pushService != null)
        pushServiceProvider.overrideWithValue(pushService),
      if (logService != null) logServiceProvider.overrideWithValue(logService),
    ],
    child: MaterialApp(
      locale: const Locale('zh'),
      supportedLocales: const [Locale('zh'), Locale('en')],
      localizationsDelegates: [
        AppLocalizations.delegate,
        ...GlobalMaterialLocalizations.delegates,
      ],
      home: home,
    ),
  );
}

void main() {
  testWidgets('login success navigates to main shell', (tester) async {
    final repo = _FakeRepository();
    await tester.pumpWidget(_wrap(const LoginScreen(), repo));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField).at(0), '10000001');
    await tester.enterText(find.byType(TextField).at(1), 'password123');
    await tester.tap(find.text('登录'));
    await tester.pumpAndSettle();
    expect(find.byType(MainShell), findsOneWidget);
  });

  testWidgets('login failure shows error toast', (tester) async {
    final repo = _FakeRepository()..loginFails = true;
    await tester.pumpWidget(_wrap(const LoginScreen(), repo));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField).at(0), '10000001');
    await tester.enterText(find.byType(TextField).at(1), 'wrong');
    await tester.tap(find.text('登录'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));
    expect(find.textContaining('invalid credentials'), findsOneWidget);
  });

  testWidgets('login registers JPush token via push service', (tester) async {
    final sdk = _FakePushSdk();
    final registered = <String>[];
    final pushService = PushService(
      sdk: sdk,
      appKey: 'app-key',
      registerToken: (token, platform, provider) async {
        registered.add('$token|$platform|$provider');
      },
      unregisterToken: (_) async {},
    );
    final repo = _FakeRepository();
    await tester.pumpWidget(
      _wrap(const LoginScreen(), repo, pushService: pushService),
    );
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField).at(0), '10000001');
    await tester.enterText(find.byType(TextField).at(1), 'password123');
    await tester.tap(find.text('登录'));
    await tester.pumpAndSettle();
    expect(registered, ['rid-login|android|jpush']);
  });

  testWidgets('chat screen sends message optimistically and typing', (
    tester,
  ) async {
    final repo = _FakeRepository()
      ..loggedIn = true
      ..messages = [
        ChatMessageDto(
          messageId: BigInt.one,
          senderId: 2,
          message: 'old message',
          timestamp: DateTime.now().millisecondsSinceEpoch,
          messageType: 'text',
          mentions: Uint32List(0),
        ),
      ];
    await tester.pumpWidget(
      _wrap(const ChatScreen(peerId: 2, peerName: 'Bob', isGroup: false), repo),
    );
    await tester.pumpAndSettle();
    expect(find.text('old message'), findsOneWidget);
    await tester.enterText(find.byType(TextField).last, 'hello offline');
    await tester.pump();
    expect(repo.typingCalls, isNotEmpty);
    await tester.tap(find.byIcon(Icons.send));
    await tester.pump();
    expect(repo.sentMessages, contains('hello offline'));
    expect(find.text('hello offline'), findsOneWidget);
  });

  testWidgets('chat send failure restores input and shows error', (
    tester,
  ) async {
    final repo = _FakeRepository()
      ..loggedIn = true
      ..sendFails = true;
    await tester.pumpWidget(
      _wrap(const ChatScreen(peerId: 2, peerName: 'Bob', isGroup: false), repo),
    );
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField).last, 'hello failed');
    await tester.tap(find.byIcon(Icons.send));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));
    expect(repo.sentMessages, isEmpty);
    final field = tester.widget<TextField>(find.byType(TextField).last);
    expect(field.controller?.text, 'hello failed');
    expect(find.textContaining('发送失败'), findsOneWidget);
  });

  testWidgets('own message can be edited and recalled via long press', (
    tester,
  ) async {
    final repo = _FakeRepository()
      ..loggedIn = true
      ..messages = [
        ChatMessageDto(
          messageId: BigInt.from(10),
          senderId: 1,
          message: 'original',
          timestamp: DateTime.now().millisecondsSinceEpoch,
          messageType: 'text',
          mentions: Uint32List(0),
        ),
      ];
    await tester.pumpWidget(
      _wrap(const ChatScreen(peerId: 2, peerName: 'Bob', isGroup: false), repo),
    );
    await tester.pumpAndSettle();
    await tester.longPress(find.text('original'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('编辑'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField).last, 'edited');
    await tester.tap(find.text('保存'));
    await tester.pumpAndSettle();
    expect(repo.editedMessages, contains('edited'));

    await tester.longPress(find.text('original'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('撤回'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('确定'));
    await tester.pumpAndSettle();
    expect(repo.recalledMessages, contains(BigInt.from(10)));
  });

  testWidgets('profile diagnostics shows log path and redacted tail', (
    tester,
  ) async {
    final repo = _FakeRepository()..loggedIn = true;
    await tester.pumpWidget(
      _wrap(const ProfileTab(), repo, logService: _FakeLogService()),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('诊断日志'));
    await tester.pumpAndSettle();
    expect(find.text('/tmp/uchat.log'), findsOneWidget);
    expect(find.textContaining('token=<redacted>'), findsOneWidget);
  });

  testWidgets('message bubble renders recalled and file types', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Column(
            children: [
              MessageBubble(
                message: ChatMessageDto(
                  messageId: BigInt.one,
                  senderId: 1,
                  message: '消息已撤回',
                  mentions: Uint32List(0),
                  timestamp: 1700000000000,
                  messageType: 'text',
                ),
                isMine: true,
              ),
              MessageBubble(
                message: ChatMessageDto(
                  messageId: BigInt.two,
                  senderId: 2,
                  message: 'https://example.com/a.pdf',
                  mentions: Uint32List(0),
                  timestamp: 1700000000000,
                  messageType: 'file',
                ),
                isMine: false,
                senderName: 'Bob',
              ),
            ],
          ),
        ),
      ),
    );
    expect(find.text('消息已撤回'), findsOneWidget);
    expect(find.textContaining('https://example.com/a.pdf'), findsOneWidget);
  });
}
