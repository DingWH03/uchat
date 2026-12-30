import 'package:flutter_test/flutter_test.dart';
import 'package:uchat_app/services/push_service.dart';

class _FakePushSdk implements PushSdk {
  bool supported = true;
  bool failSetup = false;
  int setupCount = 0;
  bool permissionRequested = false;
  String? lastAppKey;
  bool? lastProduction;
  String? lastChannel;
  String currentToken = 'rid-1';
  Future<void> Function()? onConnected;

  @override
  bool get isSupported => supported;

  @override
  String get platform => 'android';

  @override
  Future<void> setup({
    required String appKey,
    required bool production,
    required String channel,
    required bool debug,
  }) async {
    if (failSetup) throw Exception('setup failed');
    setupCount++;
    lastAppKey = appKey;
    lastProduction = production;
    lastChannel = channel;
  }

  @override
  void requestNotificationPermission() {
    permissionRequested = true;
  }

  @override
  void addOnConnected(Future<void> Function() onConnected) {
    this.onConnected = onConnected;
  }

  @override
  Future<String> getRegistrationId() async => currentToken;
}

void main() {
  test(
    'registers token on login, refreshes on reconnect and unregisters on logout',
    () async {
      final sdk = _FakePushSdk();
      final registered = <String>[];
      final unregistered = <String>[];
      final service = PushService(
        sdk: sdk,
        appKey: 'app-key',
        channel: 'test-channel',
        production: true,
        registerToken: (token, platform, provider) async {
          registered.add('$token|$platform|$provider');
        },
        unregisterToken: (token) async {
          unregistered.add(token);
        },
      );

      await service.onLoggedIn();
      expect(sdk.setupCount, 1);
      expect(sdk.lastAppKey, 'app-key');
      expect(sdk.lastChannel, 'test-channel');
      expect(sdk.lastProduction, true);
      expect(sdk.permissionRequested, true);
      expect(registered, ['rid-1|android|jpush']);

      // 重复登录不重复上报同一个 registration_id
      await service.onLoggedIn();
      expect(registered, hasLength(1));

      // SDK 重连后 registration_id 变化时自动刷新
      sdk.currentToken = 'rid-2';
      await sdk.onConnected!();
      expect(registered.last, 'rid-2|android|jpush');

      await service.onLoggedOut();
      expect(unregistered, ['rid-2']);
    },
  );

  test('skips setup when unsupported or app key is empty', () async {
    final unsupported = _FakePushSdk()..supported = false;
    final registered = <String>[];
    final service = PushService(
      sdk: unsupported,
      appKey: 'app-key',
      registerToken: (token, platform, provider) async {
        registered.add(token);
      },
      unregisterToken: (_) async {},
    );
    await service.onLoggedIn();
    expect(unsupported.setupCount, 0);
    expect(registered, isEmpty);

    final noKey = _FakePushSdk();
    final serviceNoKey = PushService(
      sdk: noKey,
      appKey: '',
      registerToken: (token, platform, provider) async {
        registered.add(token);
      },
      unregisterToken: (_) async {},
    );
    await serviceNoKey.onLoggedIn();
    expect(noKey.setupCount, 0);
    expect(registered, isEmpty);
  });

  test('retries setup after failure', () async {
    final sdk = _FakePushSdk()..failSetup = true;
    final registered = <String>[];
    final service = PushService(
      sdk: sdk,
      appKey: 'app-key',
      registerToken: (token, platform, provider) async {
        registered.add(token);
      },
      unregisterToken: (_) async {},
    );

    await service.onLoggedIn();
    expect(registered, isEmpty);

    sdk.failSetup = false;
    await service.onLoggedIn();
    expect(sdk.setupCount, 1);
    expect(registered, ['rid-1']);
  });
}
